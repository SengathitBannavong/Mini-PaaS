# Algorithms

How each moving part works, with the code that does it. Numbers are copied from the code; see [Constants](#constants).

## 1. Host routing

`Router::find_route` (`router/mod.rs`)

1. Take the `Host` header; drop everything from the first `:` (the port).
2. Lower-case it (ASCII).
3. Look it up in `HashMap<String, Arc<Route>>` under a read lock and clone the `Arc`.

Cost: one hash lookup. The read lock is held only for the lookup; the request then works on its own `Arc<Route>`, so a swap in the middle of a request does not affect it.

**Swap** (`Router::set_route`): build a complete new `Route`, take the write lock, `insert` (replaces the old `Arc`). Readers see the old or the new Route, never a mix. The old Route stays alive while any request still holds it, which is what draining counts on.

## 2. Load balancing: round-robin over Ready Replicas

`Route::next_backend` (`router/mod.rs`)

```
healthy = [b for b in backends if b.healthy]
if healthy is empty → None (503)
i = current.fetch_add(1) % len(healthy)
return healthy[i]
```

- `current` is an `AtomicUsize`: no lock between concurrent requests; `Relaxed` ordering is enough because only the spread matters, not the exact order.
- The counter runs over the *Ready* list, so a Replica that becomes unhealthy is skipped from the next request on.
- Not weighted, not least-connections: every Replica of a Version is the same image with the same limits, so equal share is the right default.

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

`deploy::run` (`control/deploy.rs`), `docker.rs`

```
blue  = containers labelled minipaas.host=<host>          (listed before green exists)
emit pulling
spec  = pull(image)                → digest + port         (≤ 300 s)
emit starting
green = start N containers of spec.digest                  (any error → remove green, fail)
emit waiting_ready
wait_ready(green)                  every 100 ms, all 2xx   (≤ 60 s, else remove green, fail)
old   = router.find_route(host)
router.set_route(host, green)      ← the swap
emit draining
cut   = drain(old, 30 s)
remove blue
record + emit succeeded / failed
```

- **Version = digest.** The container is created from `repo@sha256:…`, not the tag, so the Version that runs is exactly the one recorded.
- **Tag**: an image without tag or digest gets `:latest`; the Engine API would otherwise pull every tag of the repository.
- **Port**: the one in the request, else the image's single `EXPOSE`; zero or several → error.
- **Env**: the request's `env` is given to every green Replica; it is not copied from blue, so a deploy without it starts the new Version without it.
- **Failure before the swap** never touches the Routing table or blue.
- **Timings** (`pull_ms`, `start_ms`, `ready_ms`, `drain_ms`) are returned with `?wait=true` and logged; they explain the Route-effective time in the benchmark.

## 7. Draining

`deploy::drain`

```
deadline = now + 30 s
loop:
    sleep 50 ms            ← first, so a request that picked blue just before the swap has registered
    n = old_route.in_flight()
    if n == 0 or now ≥ deadline: return n     (n = requests cut, reported as `cut`)
```

After it returns, blue's containers are removed; any request still running on them fails. Requests longer than 30 s are therefore cut ([limitation](../ARCHITECTURE.md#limitations)).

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

`AppState::emit`, `api::events`

- One `tokio::sync::broadcast` channel, capacity 256 messages. Each event is a JSON string `{id, host, step, detail, at}`.
- `emit` first appends the event to the `events` table, then broadcasts it. The UI loads the recorded log (`GET /deployments/{id}/events`) after a reload and follows live events from there, skipping ones it already has (same `at` and `step`).
- `emit` ignores "no listener", so deploys never wait for the UI.
- Each `GET /events` subscribes and gets every event sent after it connected. A listener more than 256 events behind gets `Lagged`; the stream skips the missed events instead of closing.
- `axum` sends a keep-alive comment every 15 s so proxies do not close an idle stream.

## 10. Password hashing and checking

`auth::hash_password`, `auth::verify_password`; see [security.md](security.md#admin-password)

- **argon2id** with the crate defaults (19 MiB memory, 2 iterations, 1 lane), 16-byte random salt from the OS.
- Output is a PHC string that carries algorithm, version, parameters, salt and hash: `$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>`.
- Verify parses that string, hashes the given password with the same salt and parameters, and compares.
- Runs in `spawn_blocking`: hashing is slow on purpose and must not block the async threads.

## 11. API key compare (constant time)

`require_auth` (`control/api.rs`)

```
ok = len(got) == len(key) and fold(0, acc | (a XOR b) for a, b in zip(got, key)) == 0
```

Every byte is compared even after a mismatch, so the response time does not reveal how many leading bytes were right. The length is not secret (≥ 32 is documented).

## 12. Sessions

`auth::Sessions`

- Token = 32 bytes from the OS RNG, hex-encoded (64 chars). Map `token → expiry` (now + 8 h) behind a `Mutex`.
- `valid` first drops every expired entry, then looks the token up. Expiry is enforced by the server, not only by the cookie's `Max-Age`.
- Several sessions may exist at once (several browsers); logout removes only its own token.

## Constants

| Value | Meaning | Where |
|---|---|---|
| 10 s | health check interval | `main.rs` (`start_health_checks(.., 10)`) |
| 3 s | health check timeout | `router/health.rs` |
| 100 ms / 60 s | Ready polling / limit during a deploy | `deploy.rs` `wait_ready` |
| 50 ms / 30 s | drain polling / limit | `deploy.rs` `drain`, `run` |
| 3 s | `MINIPAAS_DRAIN=fixed` wait | `deploy.rs` `run` |
| 300 s | image pull limit | `docker.rs` `pull` |
| 256 | SSE broadcast buffer | `main.rs` |
| 50 | rows in `GET /deployments` | `api.rs` `history` |
| 8 h | session lifetime | `auth.rs` `TTL`, cookie `Max-Age=28800` |
| 32 chars | minimum API key length | `main.rs` |
| 5 s | UI refresh of apps and history | `ui/src/App.tsx` |
