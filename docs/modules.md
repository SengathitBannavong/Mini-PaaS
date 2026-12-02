# Modules

Every source file, what it owns, and its main types and functions. Paths are relative to `minipaas/`. For how the parts work together see [ARCHITECTURE.md](../ARCHITECTURE.md); for the algorithms see [algorithms.md](algorithms.md).

```
minipaas/
├── src/
│   ├── main.rs                 start-up, Router accept loop, handle_request
│   ├── router/                 data plane: Host routing, health, proxying
│   │   ├── mod.rs              Router, Route, Backend, InFlight
│   │   ├── proxy.rs            pooled client, forward_request
│   │   ├── health.rs           periodic health checks
│   │   └── middleware/         Middleware trait + pipeline, logging, headers
│   └── control/                control plane: API, auth, deploys, Docker, SQLite
│       ├── api.rs              axum routes and handlers
│       ├── auth.rs             argon2, sessions, cookie
│       ├── deploy.rs           AppState, Deployment steps, recover
│       ├── docker.rs           bollard calls
│       └── db.rs               deployments table
├── ui/                         admin UI (Vite + React + TypeScript)
├── build.rs                    rebuild when ui/dist changes
├── examples/backend.rs         test app for benchmarks
└── Dockerfile                  packs the test app as testapp:<VERSION>
```

Dependency direction: `main` → `control` → `router`. `router` knows nothing about Docker, SQLite or auth.

## `src/main.rs`

Process entry point.

| Item | Does |
|---|---|
| `main` | `minipaas hash-password`: read one line from stdin, print its argon2 PHC string, exit. Otherwise: check `MINIPAAS_API_KEY` (≥ 32 chars), build `AppState`, warn if `MINIPAAS_ADMIN_HASH` is unset, start health checks (10 s), build the middleware pipeline, bind `127.0.0.1:3000` and `127.0.0.1:3001`, run `deploy::recover`, then serve both until one fails |
| `Gateway` | Router-side state: `Arc<Router>`, `MiddlewarePipeline`, pooled `HttpClient` |
| `serve` | Accept loop: one task per connection, `hyper` HTTP/1.1 |
| `handle_request` | Middleware → find Route → pick Replica → `InFlight` guard on the body → forward → middleware. `404` no Route, `503` no Ready Replica |
| test `routes_by_host_and_swaps_at_runtime` | End to end: Host matching ignores case and port, path/query/cookie arrive unchanged, unknown host 404, swap takes effect on the next request |

## `src/router/mod.rs`

The Routing table.

| Item | Does |
|---|---|
| `Backend` | One **Replica**: `url`, `host`, `port`, `healthy`, `in_flight: Arc<AtomicUsize>` (shared by clones). `Backend::new("http://ip:port")` |
| `Route` | One host: `health_path`, `RwLock<Vec<Backend>>`, round-robin counter `current` |
| `Route::next_backend` | Round-robin over Ready Replicas; `None` if none |
| `Route::in_flight` | Sum of In-flight requests over its Replicas (used by draining) |
| `Route::get_backends`, `set_backend_health` | Used by the health checker; logs Ready changes |
| `Router` | `RwLock<HashMap<host, Arc<Route>>>` |
| `Router::set_route` | Build a new `Route`, swap it in for the lower-cased host |
| `Router::find_route` | Strip port, lower-case, clone the `Arc<Route>` |
| `Router::all_routes` | Snapshot for health checks and `GET /apps` |
| `InFlight` | RAII guard: `+1` on create, `-1` on drop |

## `src/router/proxy.rs`

| Item | Does |
|---|---|
| `HttpClient`, `new_client` | `hyper-util` legacy client: keeps idle keep-alive connections per Replica |
| `forward_request` | Absolute URI `http://<replica><path?query>`, remove hop-by-hop headers (`connection`, `keep-alive`, `proxy-connection`, `te`, `trailer`, `transfer-encoding`, `upgrade`), set `x-forwarded-for` to the client IP. Connection error → `502 Bad Gateway` |

## `src/router/health.rs`

| Item | Does |
|---|---|
| `start_health_checks(router, secs)` | Background task: every `secs`, check every Replica of every Route, one after another |
| `check_backend(host, port, path)` | `GET path` over a fresh connection; `true` only for `2xx` within 3 s. Also used by `deploy::wait_ready` |

## `src/router/middleware/`

| File | Item | Does |
|---|---|---|
| `mod.rs` | `Middleware` trait | `on_request` (may answer early with `Err(response)`), `on_response`, `name` |
| | `MiddlewarePipeline` | Requests in order of `add`, responses in reverse |
| | `RequestContext` | Client IP, start time, `Origin` header |
| `logging.rs` | `LoggingMiddleware` | `--> METHOD path (from ip)` / `<-- status (ms)`; only when `MINIPAAS_ACCESS_LOG` is set |
| `headers.rs` | `AddHeadersMiddleware` | Adds fixed headers: `X-Gateway` on requests, `X-Powered-By` on responses |

## `src/control/api.rs`

The control plane HTTP API (`axum`). Endpoint reference: [api.md](api.md).

| Item | Does |
|---|---|
| `app(state)` | Builds the routes; `route_layer(require_auth)` covers only the routes declared before it |
| `require_auth` | Valid session cookie → pass. Else `Authorization: Bearer` equal to the API key (constant-time) → pass. Else `401` |
| `list_apps` | `GET /apps` from the Routing table |
| `login`, `logout` | argon2 check on a blocking thread, set / clear the cookie |
| `deploy_handler` | Validate host, `deploy::start`, `202` / `409` / result with `?wait=true` |
| `history` | `GET /deployments`: last 50 rows |
| `deployment_events` | `GET /deployments/{id}/events`: recorded log of one Deployment |
| `events` | `GET /events`: SSE stream of the broadcast channel |
| `Ui`, `ui` | `rust-embed` of `ui/dist`; unknown paths get `index.html`; `assets/*` cached for a year, the rest `no-cache` |
| `log_request` | `[api] --> / <--` lines with status and latency; never logs headers |

## `src/control/auth.rs`

| Item | Does |
|---|---|
| `hash_password` | Random salt (`OsRng`), argon2id default parameters, PHC string |
| `verify_password` | Parse the PHC string, re-hash with its salt and parameters, compare |
| `Sessions` | `Mutex<HashMap<token, expiry>>`: `create` (32 random bytes, hex, 8 h), `valid` (drops expired entries first), `remove` |
| `token_from_cookie` | Find `minipaas_session` in a `Cookie:` header |
| `COOKIE` | `"minipaas_session"` |

## `src/control/deploy.rs`

| Item | Does |
|---|---|
| `AppState` | Shared by all handlers: `router`, `docker`, `deploy_lock`, `events` (broadcast, 256), `api_key`, `admin_hash`, `sessions`, `db` |
| `AppState::emit` | Record one progress event in SQLite and send it to SSE listeners |
| `DeployReq` / `DeployRes` | Request body (`image`, `port`, `health_path`, `replicas`, `env`) / result with per-step timings and `cut` |
| `env_list` | `{"NAME": "v"}` → `["NAME=v"]`, rejects bad names |
| `start` | Take the deploy lock without waiting (`None` = busy), insert the DB row, spawn the task that runs, records and emits the result |
| `run` | pull → start green → wait Ready → swap Route → drain blue → remove blue |
| `drain` | Poll blue's In-flight count every 50 ms until 0 or the limit |
| `wait_ready` | All green Replicas healthy, polled every 100 ms, 60 s limit |
| `recover` | Rebuild Routes from labelled containers at start-up; per host keep the newest Version's running containers, remove the rest |

## `src/control/docker.rs`

| Item | Does |
|---|---|
| `pull` | Pull (300 s limit), find the digest for this repo, choose the port (given, or the single `EXPOSE`) |
| `with_tag` | `postgres` → `postgres:latest`: without a tag the Engine API would pull every tag |
| `repo_of` | `localhost:5000/app:v1` → `localhost:5000/app` |
| `start_replica` | Create + start a container from the digest with the three `minipaas.*` labels and the request's env; optional CPU pinning (`MINIPAAS_REPLICA_CPUS`); return its bridge URL |
| `replica_url`, `url_of` | `http://<bridge IP>:<port>` of a container |
| `list` | Containers with the `minipaas.host` label (all, or one host), stopped ones included |
| `remove` | Force-remove a container |
| `Error` | `Box<dyn Error + Send + Sync>`: all control-plane errors |

## `src/control/db.rs`

| Item | Does |
|---|---|
| `open` | Create the `deployments` table if needed; mark rows still `running` as `failed` / `interrupted` |
| `start`, `set_digest`, `finish` | Insert a `running` row; record the digest after pull; set `succeeded` or `failed` + error |
| `recent(limit)` | Newest first, as JSON for `GET /deployments` |
| `add_event`, `events(id)` | Append one progress event; read one Deployment's log |

Schema:

| Column | Type | Note |
|---|---|---|
| `id` | INTEGER PK | Deployment id, also in SSE events |
| `host`, `image` | TEXT | as requested (`image` is the tag) |
| `digest` | TEXT NULL | what actually ran; NULL if the pull failed |
| `replicas` | INTEGER | |
| `status` | TEXT | `running` / `succeeded` / `failed` (CHECK) |
| `error` | TEXT NULL | |
| `started_at`, `finished_at` | TEXT | UTC, ISO 8601 with ms |

`events`: `deployment_id` (→ `deployments.id`), `at`, `step`, `detail`: one row per progress event, the same lines SSE sends.

## `ui/` (admin UI)

| File | Does |
|---|---|
| `src/App.tsx` | One file, five components: `Login`, `DeployForm`, `Progress` (step bar + event table), `AppsTable`, `HistoryTable`. On load calls `/apps`; `401` shows `Login`. While logged in: shows the latest Deployment's recorded log, then follows `EventSource('/events')`; a click on a history row shows that Deployment's log. Refreshes `/apps` + `/deployments` every 5 s and after each finished Deployment |
| `src/progress.ts` | Pure UI logic: `mergeEvent`, `stepClasses`, `STEPS`, `runningId`, `parseEnv` (tested by `progress.test.ts`) |
| `src/index.css` | Imports the theme, page layout, step bar and tables |
| `src/theme/` | TeamTrace theme v0.1.0 (tokens, `tt-*` components, fonts) |
| `vite.config.ts` | Dev server proxies the API paths to `127.0.0.1:3001` |
| `public/favicon.svg` | Icon |

## Tests

| Where | Covers |
|---|---|
| `main.rs` | Host routing and runtime swap, end to end |
| `control/api.rs` | Over real HTTP, no Docker: 401 without / with a wrong key, `/login` 404 without hash, bad host 400, bad env name 400, 409 while a Deployment runs, recorded log returned in order |
| `control/deploy.rs` | `env_list` formats `NAME=value` and rejects bad names |
| `router/mod.rs` | In-flight counting survives a Route swap; Host matching |
| `control/auth.rs` | Hash/verify, sessions, cookie parsing |
| `control/db.rs` | Records Deployments and their events; `interrupted` on reopen |
| `control/docker.rs` | `repo_of`, `with_tag`; pull → start → reach by IP (`--ignored`, needs Docker) |
| `ui/src/progress.test.ts` | `mergeEvent` (no duplicates after a reload, a new Deployment replaces the log), `stepClasses`, `runningId` (deploy button off while one runs), `parseEnv` (env box). `npm test`, Node's built-in runner |

Run them: [development.md](development.md#tests).
