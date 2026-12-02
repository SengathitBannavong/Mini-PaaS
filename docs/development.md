# Development

How to set up, run, test and change Mini PaaS. Settings: [configuration.md](configuration.md). Code layout: [modules.md](modules.md).

## Requirements

| Tool | Why |
|---|---|
| Linux + Docker Engine | the Router reaches containers by IP ([ADR 0002](adr/0002-route-to-container-ip-on-bridge.md)); your user must be able to use Docker |
| Rust, edition 2024 (`rustup`) | `minipaas` |
| Node.js 20+ and npm | admin UI only |
| `vegeta`, `jq`, `python3` | benchmarks only ([benchmarking.md](benchmarking.md)) |

## First setup

```sh
git clone https://github.com/SengathitBannavong/Mini-PaaS && cd Mini-PaaS/minipaas
(cd ui && npm ci && npm run build)       # UI, needed once so the API serves something at /
cargo build
cp .env.example .env
openssl rand -hex 32                     # -> MINIPAAS_API_KEY
cargo run -q -- hash-password            # type a password -> MINIPAAS_ADMIN_HASH
# put both values into .env, in single quotes
```

## Run

**Working on Rust only** (one terminal; UI from `ui/dist` on disk):

```sh
cd minipaas && set -a && . ./.env && set +a && cargo run
# API + UI: http://127.0.0.1:3001   Router: http://127.0.0.1:3000
```

**Working on the UI** (two terminals; the page reloads on save):

```sh
# 1
cd minipaas && set -a && . ./.env && set +a && cargo run
# 2
cd minipaas/ui && npm run dev            # open http://localhost:5173
```

Vite forwards `/apps`, `/deployments`, `/events`, `/login`, `/logout` to `:3001`, so the page and the API share one origin and the login cookie works as in production. A new API path must be added to that list in `ui/vite.config.ts`.

**Release build** (what users run; the UI is inside the binary):

```sh
cd minipaas
(cd ui && npm run build)                 # always before cargo build --release
cargo build --release
set -a && . ./.env && set +a && target/release/minipaas
```

`build.rs` makes cargo rebuild when `ui/dist` changes, so a new UI build is never left out of the binary.

**Try a deploy** without the UI:

```sh
curl -X POST "http://127.0.0.1:3001/apps/app.localhost/deploy?wait=true" \
     -H "Authorization: Bearer $MINIPAAS_API_KEY" -H 'Content-Type: application/json' \
     -d '{"image":"traefik/whoami:latest"}'
curl -H 'Host: app.localhost' http://127.0.0.1:3000/
```

Clean up the containers it made: `docker ps -aq --filter label=minipaas.host | xargs -r docker rm -f`.

## Tests

```sh
cd minipaas
cargo test                     # unit + end-to-end router tests, no Docker needed
cargo test -- --ignored        # also the Docker test (pulls traefik/whoami, needs network)
cd ui && npm test              # UI logic (node --test, no framework)
```

What each test covers: [modules.md § Tests](modules.md#tests). The full version-switch check is the demo: `temp/demo.sh --auto` (local only) or the benchmark.

Add a test with every change to logic: one small `#[test]` next to the code it checks, the smallest thing that fails if the logic breaks. A bug fix gets a test that fails without the fix; a bug worth remembering also gets a post-mortem in `docs/postmortems/` (see [docs/README.md](README.md#post-mortems)).

## Lint and format

```sh
cd minipaas
cargo fmt
cargo clippy                   # 4 known warnings in router/middleware/mod.rs; add no new ones
cd ui && npm run lint          # oxlint
cd ui && npm run build         # also type-checks (tsc -b)
```

## Changing things

### Add an API endpoint

1. Handler in `control/api.rs`; register it in `app()` **above** `route_layer(require_auth)` if it needs a login, below it if public.
2. If the UI calls it: add the path to the proxy list in `ui/vite.config.ts`.
3. Document it in [api.md](api.md) (method, path, auth, body, every status).

### Add a Deployment step

1. Do the work in `deploy::run`; call `s.emit(id, &host, "<step>", detail)` before it.
2. UI: add the step to `STEPS` and `STEP_LABEL` in `ui/src/App.tsx`.
3. Update the step table in [api.md](api.md#get-events) and [algorithms.md](algorithms.md#6-deployment-blue-green).

### Add a Router middleware

Implement `Middleware` (`router/middleware/`), `pipeline.add(...)` in `main.rs`. Requests run in the order added, responses in reverse. Keep it cheap: it runs on every proxied request and shows in the benchmark.

### Change a timeout or limit

Change the code, then the [Constants](algorithms.md#constants) table. If it affects the Version switch, re-run the benchmark before quoting numbers.

### Change the UI look

The theme lives in `ui/src/theme/` (copied from TeamTrace theme v0.1.0). Use its `tt-*` classes and `var(--…)` tokens; put page layout in `ui/src/index.css`. Text in the UI is Vietnamese.

## Conventions

- **Words**: use the glossary ([CONTEXT.md](CONTEXT.md)) in code, comments and docs: Replica, not backend; Ready, not healthy.
- **Language**: code, comments and repo docs in English; reports for the advisor in Vietnamese.
- **Keep it small**: standard library and existing crates first; no abstraction with one implementation. A deliberate shortcut gets a `ponytail:` comment naming its limit (e.g. in-memory sessions in `auth.rs`).
- **Never log secrets**: no headers, no bodies, no tokens.
- **Work tracking**: GitHub issues and milestones are the single source of truth.

### Commits

```
type(scope) summary in imperative, with the milestone if any (closes #N)

Optional body: what and why, wrapped at ~72 chars.
```

| `type` | For |
|---|---|
| `feat` | new behaviour |
| `fix` | bug fix |
| `add` | new file, script or data that is not a feature (bench sets, charts) |
| `docs` | documentation only |
| `refactor`, `test`, `chore` | as usual |

`scope` is the area: `router`, `control`, `ui`, `bench`, `readme`, … End with `(closes #N)` when the commit finishes an issue, `(refs #N)` when it is part of one.

Example: `feat(control) M6 async deploy: 202/409, ?wait=true, SSE /events (closes #27)`

Benchmark results record the git commit; commit before a benchmark run, a `-dirty` tree is flagged.
