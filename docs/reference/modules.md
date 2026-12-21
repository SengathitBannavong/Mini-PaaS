# Modules

Which file does what. Paths are relative to `minipaas/`. How the parts work together: [ARCHITECTURE.md](https://github.com/SengathitBannavong/Mini-PaaS/blob/main/ARCHITECTURE.md); how each algorithm works: [algorithms.md](../concepts/deployments.md).

Dependency direction: `main` → `control` → `router`. `router` knows nothing about Docker, SQLite or auth. Tests sit next to the code they check (`#[cfg(test)]`, `ui/src/progress.test.ts`).

## Router (data plane)

| File | Does | Main items |
|---|---|---|
| `src/main.rs` | Start-up: check env, build `AppState`, start health checks, bind `:3000` and `:3001`, `recover`, serve. `minipaas hash-password` sub-command; any other sub-command goes to `cli` | `handle_request` (middleware), `forward`: Route → Replica → `InFlight` guard → proxy |
| `src/cli.rs` | Command line client of the API ([cli.md](./cli.md)) | `run` (sub-commands), `Api` (URL + key from env or `~/.config/minipaas/credentials`), `deploy` (polls the events), `rollback` |
| `src/router/mod.rs` | The Routing table | `Router` (`set_route` swaps one host, `find_route`, `remove_route`), `Route` (`next_backend` round-robin, `in_flight`), `Backend` = Replica, `InFlight` RAII guard |
| `src/router/proxy.rs` | Pooled keep-alive client | `forward_request`: drop hop-by-hop headers, set `X-Forwarded-For`, `502` on connect error |
| `src/router/health.rs` | Health checks every 10 s | `check_backend`: `GET path`, `2xx` within 3 s (also used by deploys) |
| `src/router/middleware/` | Pipeline: requests in order, responses in reverse | `LoggingMiddleware` (only with `MINIPAAS_ACCESS_LOG`), `AddHeadersMiddleware` |

## Control plane

| File | Does | Main items |
|---|---|---|
| `src/control/api.rs` | HTTP API ([api.md](./api.md)) and the embedded UI | `app()` (routes; `require_auth` covers those declared before it), `require_auth`, `delete_app`, `deployment_logs`, `events` (SSE), `Ui` (`rust-embed` of `ui/dist`) |
| `src/control/auth.rs` | Password and sessions ([security.md](../concepts/security.md)) | `hash_password`, `verify_password`, `Sessions` |
| `src/control/deploy.rs` | Deployments | `AppState`, `Deployment` (`emit`, `progress`), `start` (deploy lock), `run` + `PIPELINE` (steps `pull`, `start_green`, `wait_green`, `switch_version`), `merge_env`, `check_env`, `wait_ready`, `drain`, `recover` |
| `src/control/docker.rs` | Every Docker call (`bollard`) | `pull` (+ `PullProgress`, `with_tag`), `start_replica` (`NewReplica`; 5 `minipaas.*` labels: `host`, `port`, `health_path`, `env_keys`, `deployment`), `list`, `stop`, `remove`, `exited`, `logs`, `user_env` |
| `src/control/db.rs` | SQLite history | `open` (create / migrate, mark `interrupted`), `start` / `finish`, `removed`, `recent`, `get`, `current`, `add_event`, `events` |

### Schema

`deployments`: `id` (also in SSE events), `host`, `image` (as requested), `digest` (NULL if the pull failed), `replicas`, `status` (`running` / `succeeded` / `failed` / `removed`), `error`, `started_at`, `finished_at` (UTC, ISO 8601).

`events`: `deployment_id` → `deployments.id`, `at`, `step`, `detail`; the same lines SSE sends.

## Admin UI (`ui/`)

Vite + React + TypeScript. Hash routing; the UI text is Vietnamese.

| File | Page / job |
|---|---|
| `src/App.tsx` | Shell: login on `401`, shared data (apps, history, live log over `EventSource('/events')`), refresh every 5 s |
| `src/pages/Apps.tsx` | `#/`: Apps + history of all Apps |
| `src/pages/Deploy.tsx` | `#/deploy`: new App or update; sends the fields as shown (`FormData`, so a browser autofill is not lost); keeps typed env until the Deployment succeeds |
| `src/pages/AppDetail.tsx` | `#/apps/:host`: Version, Replicas, env names, container log, history, delete |
| `src/pages/DeploymentDetail.tsx` | `#/deployments/:id`: steps, log, container log, redeploy this digest (roll back) |
| `src/EnvEditor.tsx` | Env rows after Vercel's editor; values masked with show / hide; paste a `.env` |
| `src/ui.tsx` | Shared components: `Log`, `History`, `Status`, `ContainerLogs`, `Login`, … |
| `src/progress.ts` | Pure logic, tested by `progress.test.ts` |
| `src/theme/` | TeamTrace theme (`tt-*` classes, tokens) |
| `vite.config.ts` | Dev server forwards the API paths to `:3001` |

## Other

| Path | Does |
|---|---|
| `build.rs` | Rebuild when `ui/dist` changes (release builds embed it) |
| `examples/backend.rs`, `Dockerfile` | Slow test app `testapp:vN` for benchmarks |
| `Dockerfile.release` | The minipaas image: UI, server and CLI ([installation](../guide/installation.md)) |
| `minipaas.service`, `../.github/workflows/release.yml` | systemd unit; a `v*` tag builds the binary and publishes both on GitHub Releases ([installation](../guide/installation.md)) |
| `../bench/` | Load tests ([benchmarking.md](../guide/benchmarking.md)) |

The code says `Backend` and `Gateway` where the docs say **Replica** and **Router** ([Glossary](../concepts/glossary.md)).
