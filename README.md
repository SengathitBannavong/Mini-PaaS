# Mini PaaS

A single-node Platform-as-a-Service: give it a Docker image and a domain name, and it runs the image as an app and routes HTTP traffic to it — including while switching to a new version, without dropping requests.

The core is an ingress **router written from scratch** in Rust (`tokio` + `hyper`). The goal is not to compete with real platforms but to understand how they work and to **measure** what happens during a version switch, compared with Nginx (`nginx -s reload`) and Traefik.

> **Status:** M1–M5 and M7 done: Host router, control plane, health checks + load balancing, blue-green deploy with connection draining, benchmark ([bench/results](bench/results/)), auth. The admin UI (M6) works; the public demo URL is next. Progress is tracked in [GitHub milestones](https://github.com/SengathitBannavong/Mini-PaaS/milestones).

This is a university project (Project III, IT3940, Hanoi University of Science and Technology). The full proposal is in [`docs/proposal.md`](docs/proposal.md).

## Quickstart

Requirements: Linux with Docker Engine (the router reaches containers by their IP, so Docker Desktop on Mac/Windows does not work — [ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)), Rust (edition 2024), Node.js 20+ (only to build the admin UI).

### Run (release)

One binary: router on `127.0.0.1:3000`, control plane API + admin UI on `127.0.0.1:3001`. The release build embeds the UI from `minipaas/ui/dist`, so build the UI first.

```sh
cd minipaas
(cd ui && npm ci && npm run build)   # -> ui/dist, baked into the binary below
cargo build --release

export MINIPAAS_API_KEY=$(openssl rand -hex 32)   # required, at least 32 chars: API key for curl / CI
export MINIPAAS_ADMIN_HASH=$(read -rsp 'admin password: ' pw; echo "$pw" | target/release/minipaas hash-password)
target/release/minipaas
```

Open http://127.0.0.1:3001/ and log in with the admin password. Without `MINIPAAS_ADMIN_HASH` the browser login is off and only the API key works.

| Variable | Required | Meaning |
|---|---|---|
| `MINIPAAS_API_KEY` | yes | `Authorization: Bearer …` key for the API, ≥ 32 chars |
| `MINIPAAS_ADMIN_HASH` | no | argon2 hash of the admin password (from `minipaas hash-password`), enables the UI login |
| `MINIPAAS_DB` | no | SQLite file for deploy history, default `minipaas.db` |
| `MINIPAAS_ACCESS_LOG` | no | set to any value to log every proxied request |

### Develop

Two terminals. The UI reloads on save; Vite forwards the API paths to minipaas, so the login cookie works as in release.

Keep the settings in `minipaas/.env` (git-ignored) instead of typing them each time: `cp .env.example .env` and fill it in. Single-quote the values — the admin hash contains `$`.

```sh
# terminal 1: router + API (debug build reads ui/dist from disk, no UI embedded)
cd minipaas && set -a && . ./.env && set +a && cargo run

# terminal 2: UI with hot reload -> open http://localhost:5173
cd minipaas/ui && npm install && npm run dev
```

### Use the API

In a second terminal (export the same `MINIPAAS_API_KEY` there):

```sh
API=http://127.0.0.1:3001
AUTH="Authorization: Bearer $MINIPAAS_API_KEY"

# 2. Deploy an image for the domain app.localhost
#    ?wait=true: answer when the deploy has finished; without it the answer is 202 {"id":…} at once
curl -X POST "$API/apps/app.localhost/deploy?wait=true" -H "$AUTH" -H 'Content-Type: application/json' \
     -d '{"image":"traefik/whoami:latest"}'
# {"digest":"traefik/whoami@sha256:…","replicas":["http://172.17.0.2:80"]}

# 3. Send a request through the router
curl -H 'Host: app.localhost' http://127.0.0.1:3000/

# 4. Deploy again with 2 Replicas: blue-green switch, requests are spread over both
curl -X POST "$API/apps/app.localhost/deploy?wait=true" -H "$AUTH" -H 'Content-Type: application/json' \
     -d '{"image":"traefik/whoami:latest","replicas":2}'

# 5. See the routing table, the deploy history, and live progress (Server-Sent Events)
curl -H "$AUTH" "$API/apps"
curl -H "$AUTH" "$API/deployments"
curl -N -H "$AUTH" "$API/events"
```

A second deploy while one is running gets `409`.

Deploy request body:

| Field | Required | Default |
|---|---|---|
| `image` | yes | — (must be in a registry: the Version is recorded by digest) |
| `port` | no | the image's single `EXPOSE` port |
| `health_path` | no | `/` |
| `replicas` | no | `1` |
| `env` | no | none — `{"NAME":"value"}` for every Replica; not stored, send it on every deploy |

A deploy that does not become Ready within 60 s is rolled back: the running Version keeps serving and the new containers are removed. Deploy history is kept in SQLite (`minipaas.db`, or the path in `MINIPAAS_DB`) and shown in the UI:

```sh
sqlite3 minipaas/minipaas.db 'select id, image, digest, status, error from deployments'
```

Stop with Ctrl-C. Deployed containers keep running; on the next start minipaas rebuilds the routes from them. To remove them: `docker ps -aq --filter label=minipaas.host | xargs -r docker rm -f`.

Run the tests:

```sh
cd minipaas && cargo test
cargo test -- --ignored   # also the tests that need Docker and network
```

Load test (needs [vegeta](https://github.com/tsenart/vegeta) and `python3`): see [`docs/benchmarking.md`](docs/benchmarking.md).

## Repository layout

```
minipaas/          Rust crate: router + control plane in one process
  src/             router/ and control/ modules, see docs/modules.md for a file-by-file map
  examples/        backend.rs: slow test app used as a Replica
  ui/              admin UI: Vite + React + TypeScript, TeamTrace theme (src/theme/)
  build.rs         rebuilds the binary when ui/dist changes
  Dockerfile       builds the test app image (testapp:vN)
bench/             load-test scripts (vegeta + per-second report)
docs/
  CONTEXT.md       glossary — the words this project uses and what they mean
  proposal.md      project proposal (English); proposal.vi.md is the Vietnamese original
  benchmarking.md  how to run load tests and the M5 experiment
  adr/             architecture decision records
  images/          diagrams (SVG)
```

## Documentation

Full index: [docs/README.md](docs/README.md).

| Document | Read it for |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | How the system fits together: request path, deploy flow, invariants |
| [docs/modules.md](docs/modules.md) | Which file does what |
| [docs/algorithms.md](docs/algorithms.md) | Load balancing, health checks, draining, deploy lock, SSE, hashing |
| [docs/api.md](docs/api.md) | Every API endpoint, body and status code |
| [docs/security.md](docs/security.md) | API key, admin password, sessions, known gaps |
| [docs/configuration.md](docs/configuration.md) | Environment variables, `.env`, ports, files |
| [docs/development.md](docs/development.md) | Dev setup, tests, lint, how to change things, commit style |
| [docs/CONTEXT.md](docs/CONTEXT.md) | Exact meaning of App, Version, Replica, Route, Draining, … |
| [docs/adr/](docs/adr/) | Why key design decisions were made |
| [docs/benchmarking.md](docs/benchmarking.md) | Load tests and the version-switch experiment |
| [docs/proposal.md](docs/proposal.md) | Goals, scope, evaluation method and schedule |

## Roadmap

Main goals (from the [proposal](docs/proposal.md#3-goals)):

- [x] **[M1](https://github.com/SengathitBannavong/Mini-PaaS/milestone/1)** — Router that routes by the `Host` header; routing table can change at runtime without restarting the process
- [x] **[M2](https://github.com/SengathitBannavong/Mini-PaaS/milestone/2)** — Control plane deploys an app from a Docker image and registers its route automatically
- [x] **[M3](https://github.com/SengathitBannavong/Mini-PaaS/milestone/3)** — Active HTTP health checks and load balancing (round-robin) across Replicas
- [x] **[M4](https://github.com/SengathitBannavong/Mini-PaaS/milestone/4)** — Zero-downtime blue-green deploy with connection draining
- [x] **[M5](https://github.com/SengathitBannavong/Mini-PaaS/milestone/5)** — Measure the version switch under load: failed requests, p99 latency, time until the route takes effect; compare with Nginx and Traefik
- [ ] **[M6](https://github.com/SengathitBannavong/Mini-PaaS/milestone/6)** — Web admin UI: create, deploy and watch apps; live version-switch progress over SSE
- [x] **[M7](https://github.com/SengathitBannavong/Mini-PaaS/milestone/7)** — Minimal auth for the control plane: browser session cookie + API key for CI

Stretch goals ([milestone](https://github.com/SengathitBannavong/Mini-PaaS/milestone/9)):

- [ ] **E1** — TLS via ACME using an existing library
- [ ] **E2** — Run the admin UI as an app on the platform itself

Known limitations by design: single node, HTTP/1.1 only, no WebSocket, router and control plane share one process (see [ADR 0001](docs/adr/0001-router-and-control-plane-in-one-process.md)).

## License

[MIT](LICENSE)
