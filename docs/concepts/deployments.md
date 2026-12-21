# Deployments

How a deploy runs: the deploy lock, the blue-green steps, draining, recovery at start-up, progress events and removing an App. Numbers are copied from the code; see [Constants](../reference/constants.md).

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
- **Env** (`kept_env`, `merge_env`): read the names in blue's `minipaas.env_keys` label, copy those variables from its config (`docker inspect`), apply the request's changes (`"v"` sets, `null` removes). The UI can change one variable without knowing the others ([ADR 0006](../adr/0006-app-env-kept-in-docker.md)).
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

Bench controls (`MINIPAAS_DRAIN`): `none` removes blue right after the swap, `fixed` waits 3 s. They exist only to measure what draining is worth ([Benchmarking](../guide/benchmarking.md)).

## 8. Recovery at start-up

`deploy::recover`, [ADR 0003](../adr/0003-docker-labels-are-the-source-of-truth.md)

1. List all containers with the `minipaas.host` label, stopped ones included.
2. Group by host; sort newest first.
3. Containers to keep:
   - some container runs: the running containers with the `image_id` of the newest running one;
   - none runs (the host rebooted and Docker left every container stopped): the containers of the host's last `succeeded` Deployment in SQLite (label `minipaas.deployment`). Newer stopped ones belong to failed Deployments.
4. Remove all others (old Versions, failed greens). Their env goes with them; the kept containers keep theirs ([ADR 0006](../adr/0006-app-env-kept-in-docker.md)).
5. Start the kept containers that are stopped.
6. Build the Route from the kept containers' bridge IPs, read after the start (a restarted container gets a new IP), and their `minipaas.port` / `minipaas.health_path` labels. The Route is set before the App answers; the health check takes a Replica out until it does.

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
