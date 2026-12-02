# Architecture

How Mini PaaS fits together. Read this first; the details live in [docs/](docs/README.md).

Terms in **bold** (App, Version, Replica, Route, …) have exact meanings defined in [docs/CONTEXT.md](docs/CONTEXT.md).

## Bird's-eye view

![System overview](docs/images/system-overview.svg)

Mini PaaS runs on **one Linux host with Docker Engine** as **one process** (`minipaas`) with two parts that share memory:

| Part | Listens on | Job |
|---|---|---|
| **Router** | `127.0.0.1:3000` | Receives HTTP requests, finds the **Route** for the request's `Host`, forwards it to a **Ready** **Replica** (round-robin) |
| **Control plane** | `127.0.0.1:3001` | HTTP API (`axum`): deploys images, drives Docker, keeps Deployment history in SQLite, replaces Routes, streams progress over SSE, serves the admin UI |

They share the **Routing table** in memory instead of talking over a protocol ([ADR 0001](docs/adr/0001-router-and-control-plane-in-one-process.md)).

External pieces:

| Piece | Used for |
|---|---|
| Docker Engine (via `bollard`) | Pull images, run and remove containers on the default `bridge` network. The Router reaches containers by IP, no published ports ([ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)). Container labels are the source of truth for what runs ([ADR 0003](docs/adr/0003-docker-labels-are-the-source-of-truth.md)) |
| SQLite (`rusqlite`, bundled) | History of **Deployments**: `deployments` (one row each) and `events` (their progress log) |
| Admin UI (Vite + React + TypeScript) | Built to `minipaas/ui/dist`, embedded in the release binary, served by the control plane ([ADR 0005](docs/adr/0005-async-deploy-sse-and-embedded-ui.md)) |

## Request path (Router)

One request, in order (`minipaas/src/main.rs`, `handle_request`):

1. **Accept**: one `tokio` task per TCP connection, served by `hyper` HTTP/1.1.
2. **Middleware, request side**: in the order added; any middleware may answer early. Today: access log (only with `MINIPAAS_ACCESS_LOG`), add `X-Gateway: reverse-proxy`.
3. **Find Route**: `Host` header, port stripped, lower-cased (`Users.Localhost:3000` → `users.localhost`). No Route → `404`.
4. **Pick Replica**: round-robin over the Route's Ready Replicas. None Ready → `503`.
5. **Count In-flight**: an `InFlight` guard is attached to the response body; it is dropped when the body has been fully sent ([algorithms](docs/algorithms.md#3-in-flight-counting)).
6. **Forward**: absolute URI to the Replica (path and query unchanged), hop-by-hop headers removed, `X-Forwarded-For` set, every other header kept. Pooled keep-alive client. Replica unreachable → `502`.
7. **Middleware, response side**: in reverse order. Today: access log with latency, add `X-Powered-By`.

## Routing table

```
Router
└── RwLock<HashMap<host, Arc<Route>>>
    └── Route { host, health_path, RwLock<Vec<Backend>>, round-robin counter: AtomicUsize }
        └── Backend { url, healthy, in_flight: Arc<AtomicUsize> }      (Backend = Replica)
```

- A request clones the `Arc<Route>` under a short read lock and works on that snapshot. `Router::set_route` builds a new `Route` and swaps the `Arc`, so a request sees the old Route or the new one, never a mix.
- Swaps are per host. Nothing today changes several hosts at once.
- On start the control plane rebuilds the table from the labels of running containers (`deploy::recover`, [ADR 0003](docs/adr/0003-docker-labels-are-the-source-of-truth.md)).

## Health checks

A background task (`router/health.rs`) runs every 10 s. For each Replica it sends `GET <health_path>` and marks it Ready only on a `2xx` within 3 s. Replicas that are not Ready are skipped in step 4. Deploys use the same check, every 100 ms, to decide when green is Ready.

## Deploy and Version switch

![Blue-green version switch](docs/images/version-switch.svg)

`POST /apps/{host}/deploy` → `deploy::start` → `deploy::run` in its own task:

| Step (SSE `step`) | What happens | On failure |
|---|---|---|
| `pulling` | Pull the image (≤ 300 s), read its **digest** and port (given, or the single `EXPOSE`) | Deployment `failed`, nothing else changed |
| `starting` | Start `replicas` containers of the digest on `bridge`, with labels `minipaas.host`, `.port`, `.health_path` | Remove the green containers started so far |
| `waiting_ready` | Every green Replica must answer the health check, polled every 100 ms, within 60 s | Remove green; blue keeps serving; Routes untouched |
| `draining` | **Swap the Route** to green, then wait until blue has 0 In-flight requests, at most 30 s | — |
| `succeeded` / `failed` | Remove blue, record the result in SQLite | — |

Rules:

- **One Deployment at a time** across all Apps. A second request gets `409` at once (`try_lock_owned`); the lock is held by the deploy task, not by the HTTP request.
- The deploy runs in its own task: a client that disconnects, or that got `202`, does not stop it.
- `?wait=true` answers with the result when the Deployment ends (bench, CI); otherwise `202 {"id"}` at once and progress over `GET /events`.
- Deployments still `running` when the process starts are marked `failed` / `interrupted`.

Algorithms in detail: [docs/algorithms.md](docs/algorithms.md).

## Control plane API, auth and UI

```
axum Router (control/api.rs)
├── /apps, /apps/{host}/deploy, /deployments, /events   ← require_auth: session cookie, else API key
├── /login, /logout                                       ← public
├── fallback → embedded UI (ui/dist)                      ← public; its data calls need a login
└── log_request (every route; never logs headers)
```

- **API key** (`MINIPAAS_API_KEY`, required, ≥ 32 chars) for curl, CI and `bench.sh`: `Authorization: Bearer <key>`, constant-time compare.
- **Admin password** for the browser: argon2id hash in `MINIPAAS_ADMIN_HASH`; login sets an `HttpOnly; SameSite=Strict` session cookie, 8 h, kept in memory.

Details: [docs/api.md](docs/api.md), [docs/security.md](docs/security.md), [ADR 0004](docs/adr/0004-session-cookie-plus-api-key.md).

## Code map

Paths relative to `minipaas/`. Per-file detail: [docs/modules.md](docs/modules.md).

| File | What it does |
|---|---|
| `src/main.rs` | Start-up (env, `AppState`, health checks, middleware, both listeners, `recover`), `hash-password` sub-command, Router accept loop and `handle_request` |
| `src/router/mod.rs` | `Router` (Routing table), `Route` (Replicas + round-robin), `Backend` (one Replica), `InFlight` guard |
| `src/router/proxy.rs` | Pooled HTTP client, `forward_request` |
| `src/router/health.rs` | Periodic health checks, `check_backend` |
| `src/router/middleware/` | `Middleware` trait + pipeline; `logging.rs`, `headers.rs` |
| `src/control/api.rs` | HTTP routes, `require_auth`, login/logout, SSE, UI serving, API log |
| `src/control/auth.rs` | argon2 hash/verify, `Sessions`, cookie parsing |
| `src/control/deploy.rs` | `AppState`, Deployment steps, draining, `recover` |
| `src/control/docker.rs` | Docker calls: pull, start, list, remove, container URL |
| `src/control/db.rs` | SQLite `deployments` table |
| `build.rs` | Rebuild when `ui/dist` changes (the release binary embeds it) |
| `ui/` | Admin UI (Vite + React + TS, TeamTrace theme) |
| `examples/backend.rs`, `Dockerfile` | Test app (`testapp:vN`) that answers slowly, so requests are in flight during a switch |
| `../bench/` | Load test and report ([docs/benchmarking.md](docs/benchmarking.md)) |

Naming note: the code says `Backend` where the docs say **Replica**, and `Gateway` for the **Router**'s state. The docs' words are the ones to keep.

## Invariants

These must stay true; break one only with a new ADR.

- A request sees either the old Route or the new one, never a mix.
- The Routing table changes only after the new Version is **Ready**.
- A failed deploy never affects the Version currently serving.
- At most one Deployment runs at a time.
- The router never strips a path prefix or rewrites the path, and never forwards hop-by-hop headers.
- Secrets (API key, password, session token) never appear in logs or in the UI bundle.

## Limitations

- Single node; if the process crashes, router and control plane both go down ([ADR 0001](docs/adr/0001-router-and-control-plane-in-one-process.md)).
- Linux only: the router reaches containers by IP, which Docker Desktop (Mac/Windows) does not allow ([ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)).
- Apps share Docker's `bridge` network and can reach each other by IP.
- HTTP/1.1 only, no TLS, no WebSocket or other protocol upgrades.
- Requests longer than the 30 s drain window are cut during a Version switch.
- Sessions live in memory: a restart logs the admin out. One admin account.
- Out of scope: building images from source, private registries, automatic rollback after a switch, multi-tenant isolation, path-prefix routing, multiple users.
