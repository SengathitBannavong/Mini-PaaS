# Routing

How the Router picks a Replica for each request: Host lookup, round-robin, in-flight counting and health checks. Numbers are copied from the code; see [Constants](../reference/constants.md).

## 1. Host routing

`Router::find_route` (`router/mod.rs`)

`Host` header without the port, lower-cased, looked up in `HashMap<String, Arc<Route>>`. The read lock is held only for the lookup; the request works on its own `Arc<Route>`, so a swap in the middle of a request does not affect it.

**Swap** (`Router::set_route`): build a complete new `Route`, take the write lock, `insert` (replaces the old `Arc`). Readers see the old or the new Route, never a mix. The old Route stays alive while any request still holds it, which is what draining counts on.

## 2. Load balancing: round-robin over Ready Replicas

`Route::next_backend` (`router/mod.rs`): `ready[current.fetch_add(1) % ready.len()]`, `503` if none is Ready.

- `current` is an `AtomicUsize` (`Relaxed`): no lock between requests; only the spread matters.
- Not weighted: every Replica of a Version is the same image with the same limits.

## 3. In-flight counting

`InFlight` (`router/mod.rs`), used in `handle_request` (`main.rs`)

- Each `Backend` has `in_flight: Arc<AtomicUsize>`; clones of the `Backend` share it.
- `InFlight::new` adds 1; `Drop` subtracts 1 (RAII).
- The guard is moved into the response body's `map_frame` closure, so it is dropped when the **last byte of the body** has been sent (or the client went away), not when the headers come back. A long download counts as in flight until it ends.
- `Route::in_flight()` sums the counters of its Replicas.

## 4. Health checks

`start_health_checks`, `check_backend` (`router/health.rs`)

- Every 10 s, for every Route and every Replica, one after another: new TCP connection, `GET <health_path>` with `Host: ip:port`.
- **Ready** only if the status is `2xx` within 3 s (connect + response). A TCP connect alone is not enough.
- The result updates `Backend.healthy`; changes are logged (`[health] url is now healthy/unhealthy`).
- A new Route starts with all Replicas Ready: the deploy already checked them ([Deployments §6](./deployments.md)).

Ceiling: checks are sequential, so with many Replicas one round can take longer than 10 s.
