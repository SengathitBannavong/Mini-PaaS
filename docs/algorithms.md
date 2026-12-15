# Algorithms

How each moving part works, with the code that does it. Numbers are copied from the code; see [Constants](#constants).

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
- A new Route starts with all Replicas Ready: the deploy already checked them (§6).

Ceiling: checks are sequential, so with many Replicas one round can take longer than 10 s.

## 5. Deploy lock

`deploy::start` (`control/deploy.rs`)

- `deploy_lock: Arc<tokio::sync::Mutex<()>>`, one for all Apps.
- `try_lock_owned()` does not wait: busy → the API answers `409` at once instead of queueing requests.
- The owned guard is moved into the spawned deploy task (`let _guard = guard`). It is released when the **task** ends, not when the HTTP request ends, so a client that disconnects or got `202` cannot let a second deploy start early.

## 6. Deployment (blue-green)

`deploy::run`, `PIPELINE` (`control/deploy.rs`), `docker.rs`

`run` prepares, then runs `PIPELINE`, a list of `Step { name, detail, run }`. For each step it emits `name` (history + SSE) with `detail`, times it, and stops at the first error. Steps pass their results on in `Work` (spec, green, cut).

```text
blue  = running containers labelled minipaas.host=<host>  (stopped ones removed)
env   = blue's env + the request's changes                (see below)
PIPELINE:
  pulling        spec = pull(image) → digest + port        (≤ 300 s, progress ≤ 1/s)
  starting       green = N containers of spec.digest       (any error → stop green, fail)
  waiting_ready  every 100 ms, all 2xx                      (≤ 60 s, else stop green, fail)
  draining       old = find_route(host); set_route(host, green) ← the swap; cut = drain(old, 30 s)
remove blue
record + emit succeeded / failed                          (deploy::start)
```

- **Version = digest.** The container is created from `repo@sha256:…`, not the tag, so the Version that runs is exactly the one recorded.
- **Tag**: an image without tag or digest gets `:latest`; the Engine API would otherwise pull every tag of the repository.
- **Port**: the one in the request, else the image's single `EXPOSE`; zero or several → error.
- **Env** (`kept_env`, `merge_env`): read the names in blue's `minipaas.env_keys` label, copy those variables from its config (`docker inspect`), apply the request's changes (`"v"` sets, `null` removes). The UI can change one variable without knowing the others ([ADR 0006](adr/0006-app-env-kept-in-docker.md)).
- **Pull progress**: `PullProgress` sums bytes per layer from Docker's stream; `x/y layers · MB` goes out as a live-only `progress` event, at most once a second.
- **Failure before the swap** never touches the Routing table or blue. Green is **stopped, not removed**, so its log stays readable; the next deploy of the host (or `recover`) removes it.
- **Fail fast**: every second each green container is inspected; one that exited fails the Deployment at once instead of after 60 s.
- **Timings**: one per step (`pull_ms` … `drain_ms`), returned with `?wait=true`; they explain the Route-effective time in the benchmark.

## 7. Draining

`deploy::drain`

```text
deadline = now + 30 s
loop:
    sleep 50 ms            ← first, so a request that picked blue just before the swap has registered
    n = old_route.in_flight()
    if n == 0 or now ≥ deadline: return n     (n = requests cut, reported as `cut`)
```

After it returns, blue's containers are removed; any request still running on them fails. Requests longer than 30 s are therefore cut ([limitation](https://github.com/SengathitBannavong/Mini-PaaS/blob/main/ARCHITECTURE.md#limitations)).

Bench controls (`MINIPAAS_DRAIN`): `none` removes blue right after the swap, `fixed` waits 3 s. They exist only to measure what draining is worth ([benchmarking.md](benchmarking.md)).

## 8. Recovery at start-up

`deploy::recover`, [ADR 0003](adr/0003-docker-labels-are-the-source-of-truth.md)

1. List all containers with the `minipaas.host` label, stopped ones included.
2. Group by host; sort newest first.
3. Version to keep = `image_id` of the newest **running** container.
4. Keep the running containers of that Version; remove all others (old Versions, stopped ones).
5. Build the Route from the kept containers' bridge IPs and their `minipaas.port` / `minipaas.health_path` labels.

`db::open` separately marks Deployments still `running` as `failed` / `interrupted`.

## 9. Progress events (SSE)

`Deployment::emit` (`deploy.rs`), `api::events`

- One `tokio::sync::broadcast` channel, capacity 256 messages. Each event is a JSON string `{id, host, step, detail, at}`.
- `emit` appends the event to the `events` table, then broadcasts it (never waiting for listeners). After a reload the UI loads the recorded log and continues live, skipping events it already has (same `at` and `step`).
- A listener more than 256 events behind skips the missed ones instead of closing. Keep-alive comment every 15 s.

## 10. Removing an App

`api::delete_app`

1. `try_lock` the deploy lock: busy → `409` (a Deployment would recreate the containers).
2. Remove the Route (the host now answers `404`), then every container of the host. In-flight requests are cut: nothing takes over, so there is no draining.
3. Add a `removed` history row. A later deploy of the host starts from nothing, env included.

## Constants

| Value | Meaning | Where |
|---|---|---|
| 10 s | health check interval | `main.rs` (`start_health_checks(.., 10)`) |
| 3 s | health check timeout | `router/health.rs` |
| 100 ms / 60 s | Ready polling / limit during a deploy | `deploy.rs` `wait_ready` |
| 1 s | check whether a green container exited | `deploy.rs` `wait_ready` |
| 50 (1–500) | container log lines per request | `api.rs` `deployment_logs` |
| 50 ms / 30 s | drain polling / limit | `deploy.rs` `drain`, `run` |
| 3 s | `MINIPAAS_DRAIN=fixed` wait | `deploy.rs` `run` |
| 300 s | image pull limit | `docker.rs` `pull` |
| 1 s | most frequent pull `progress` event | `docker.rs` `pull` |
| 256 | SSE broadcast buffer | `main.rs` |
| 50 | rows in `GET /deployments` | `api.rs` `history` |
| 8 h | session lifetime | `auth.rs` `TTL`, cookie `Max-Age=28800` |
| 32 chars | minimum API key length | `main.rs` |
| 5 s | UI refresh of apps and history | `ui/src/App.tsx` |
