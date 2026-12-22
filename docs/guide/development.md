---
order: 5
---

# Development

How to set up, run, test and change Mini PaaS. Settings: [configuration.md](../reference/configuration.md). Code layout: [modules.md](../reference/modules.md).

## Requirements

| Tool | Why |
|---|---|
| Linux + Docker Engine | the Router reaches containers by IP ([ADR 0002](../adr/0002-route-to-container-ip-on-bridge.md)); your user must be able to use Docker |
| Rust, edition 2024 (`rustup`) | `minipaas` |
| Node.js 20+ and npm | admin UI only |
| `vegeta`, `jq`, `python3` | benchmarks only ([benchmarking.md](./benchmarking.md)) |

## First setup

```sh
git clone https://github.com/SengathitBannavong/Mini-PaaS && cd Mini-PaaS/minipaas
(cd ui && npm ci && npm run build)
cp .env.example .env                     # API key: openssl rand -hex 32; hash: cargo run -q -- hash-password
```

Put both values in `.env`, single-quoted ([configuration](../reference/configuration.md#env-file)).

## Run

```sh
cd minipaas && set -a && . ./.env && set +a && cargo run     # API + UI :3001, Router :3000
cd minipaas/ui && npm run dev                                # second terminal, UI work: http://localhost:5173
```

- The debug build reads `ui/dist` from disk; the release build embeds it, so run `npm run build` before `cargo build --release` (`build.rs` rebuilds when `ui/dist` changes).
- Vite forwards `/apps`, `/deployments`, `/events`, `/login`, `/logout` to `:3001`, so the login cookie works as in production. A new API path must be added to `ui/vite.config.ts`.
- Remove every container minipaas made: `docker ps -aq --filter label=minipaas.host | xargs -r docker rm -f`.

## Tests

```sh
cd minipaas
cargo test                     # unit + end-to-end router tests, no Docker needed
cargo test -- --ignored        # also the Docker test (pulls traefik/whoami, needs network)
cd ui && npm test              # UI logic (node --test, no framework)
```

Every change to logic gets one small test next to the code, the smallest thing that fails if the logic breaks; a bug fix gets a test that fails without it, and a bug worth remembering a [post-mortem](../postmortems/2026-12-02-untagged-image-pulls-every-tag.md). The full Version-switch check is the benchmark.

## Lint and format

```sh
cd minipaas
cargo fmt
cargo clippy --all-targets     # no warnings; keep it that way
cd ui && npm run lint          # oxlint
cd ui && npm run build         # also type-checks (tsc -b)
```

## Changing things

### Add an API endpoint

1. Handler in `control/api.rs`; register it in `app()` **above** `route_layer(require_auth)` if it needs a login, below it if public.
2. If the UI calls it: add the path to the proxy list in `ui/vite.config.ts`.
3. Document it in [api.md](../reference/api.md) (method, path, auth, body, every status).

### Add a Deployment step

1. Write `fn <step>(d, w) -> StepFuture` in `deploy.rs` (clean up what it started on error) and add a `Step` to `PIPELINE`; `run` announces and times it.
2. UI: add the step to `STEPS` and `STEP_LABEL` (`ui/src/progress.ts`).
3. Update the step table in [API: events](../reference/api-deployments.md#get-events) and [Deployments](../concepts/deployments.md).

### Add a Router middleware

Implement `Middleware` (`router/middleware/`), `pipeline.add(...)` in `main.rs`. Requests run in the order added, responses in reverse. Keep it cheap: it runs on every proxied request and shows in the benchmark.

### Change a timeout or limit

Change the code, then the [Constants](../reference/constants.md) table. If it affects the Version switch, re-run the benchmark before quoting numbers.

### Change the UI look

The theme lives in `ui/src/theme/` (copied from TeamTrace theme v0.1.0). Use its `tt-*` classes and `var(--…)` tokens; put page layout in `ui/src/index.css`. Text in the UI is Vietnamese.

## Conventions

- **Words**: use the glossary ([Glossary](../concepts/glossary.md)) in code, comments and docs: Replica, not backend; Ready, not healthy.
- **Language**: code, comments and repo docs in English; reports for the advisor in Vietnamese.
- **Keep it small**: standard library and existing crates first; no abstraction with one implementation. A deliberate shortcut gets a `ponytail:` comment naming its limit (e.g. in-memory sessions in `auth.rs`).
- **Never log secrets**: no headers, no bodies, no tokens.
- **Work tracking**: GitHub issues and milestones are the single source of truth.

### Commits

```text
type(scope) summary in imperative, with the milestone if any (closes #N)

Optional body: what and why, wrapped at ~72 chars.
```

`type`: `feat`, `fix`, `add` (files or data that are not a feature: bench sets, charts), `docs`, `refactor`, `test`, `chore`. `scope`: `router`, `control`, `ui`, `bench`, … `(closes #N)` finishes an issue, `(refs #N)` is part of one.

Example: `feat(control) M6 async deploy: 202/409, ?wait=true, SSE /events (closes #27)`

Benchmark results record the git commit; commit before a benchmark run, a `-dirty` tree is flagged.
