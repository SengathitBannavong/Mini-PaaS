# Security

What protects the control plane, how, and what is deliberately not protected. Scope: one admin, one Linux host, a university project, not a multi-tenant service.

## Threat model

| Asset | Threat | Protection |
|---|---|---|
| Control plane (deploy = run any image on the host) | Someone else deploys | Every API call needs a session or the API key |
| Admin password | Stolen hash is cracked | argon2id, salted |
| API key | Guessed, or leaked by timing | ≥ 32 chars, constant-time compare |
| Browser session | Stolen by script (XSS), used from another site (CSRF) | `HttpOnly`, `SameSite=Strict` |
| Secrets in general | Leak through logs or git | Never logged; `.env` is git-ignored |

Out of scope: the apps themselves, the Docker daemon (whoever runs `minipaas` can already use Docker), network attackers between the browser and the host (no TLS, see [Gaps](#gaps)).

## Two ways in

| | API key | Admin password |
|---|---|---|
| For | curl, CI, `bench.sh` | the admin UI in a browser |
| Configured by | `MINIPAAS_API_KEY` (required) | `MINIPAAS_ADMIN_HASH` (optional; unset = browser login off) |
| Sent as | `Authorization: Bearer <key>` on every request | password once to `POST /login`, then the cookie |
| Stored on the server as | the key itself, in memory | argon2id hash |

Why both, and why not JWT: [ADR 0004](../adr/0004-session-cookie-plus-api-key.md).

`require_auth` (`control/api.rs`) checks the session cookie first, then the API key. It guards `/apps…`, `/deployments…` and `/events`. `/login`, `/logout` and the UI files are public; the UI shows nothing without a login because its data calls are guarded.

## API key

- At least 32 characters, or the process refuses to start. Generate with `openssl rand -hex 32` (64 hex chars, 256 bits).
- Compared in constant time: every byte is XOR-ed even after a mismatch, so timing does not reveal how many leading bytes were right.
- Never shipped to the browser: the UI uses the session cookie only.
- Rotate: change the variable and restart. There is one key; every client must be updated.
- The [CLI](../reference/cli.md) keeps it in plain text in `~/.config/minipaas/credentials`, protected only by file mode 0600 (like `~/.docker/config.json`). In CI pass `MINIPAAS_API_KEY` instead.

## Admin password

- `minipaas hash-password` prints a PHC string (`$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>`) for `MINIPAAS_ADMIN_HASH`. Single-quote it in `.env` (it contains `$`).
- **argon2id**, crate defaults (19 MiB, 2 iterations, 1 lane), 16-byte random salt: every guess costs that memory and time. No pepper.
- Checked on a blocking thread, so a slow hash never stalls other requests.
- Forgotten password: make a new hash and restart; the plain password is never stored.

## Sessions

- Token: 32 random bytes from the OS, hex. Never logged.
- 8 h, enforced by the server (`Sessions::valid` drops expired ones first), not only by the cookie.
- In memory: a restart ends every session. Several may exist; logout ends only its own.
- Cookie flags:

| Flag | Effect |
|---|---|
| `HttpOnly` | page scripts cannot read the token, so an XSS bug cannot steal it |
| `SameSite=Strict` | the browser does not send it on requests started by other sites (CSRF) |
| `Path=/`, `Max-Age=28800` | whole API, 8 h |
| no `Secure` | there is no HTTPS yet; add `; Secure` in `login()` when TLS exists |

## Environment variables of Apps

The deploy `env` often holds passwords and database URLs.

- Docker keeps the values in the container config (root-only, on disk). **minipaas never stores them**: not in SQLite, logs, SSE or API responses. Only the names are kept, in the label `minipaas.env_keys`. Each deploy reads the values back from the serving container ([ADR 0006](../adr/0006-app-env-kept-in-docker.md)).
- The UI masks typed values (show / hide per row) and never shows saved ones. It masks with CSS, not `type=password`, so password managers do not offer to save them.
- Anyone who can run `docker inspect` sees them; Docker access already means control of the host.

## Container logs

The log buttons and `GET /deployments/{id}/logs` read the App's stdout/stderr from Docker on request; minipaas never stores them. An App may print secrets in an error; only a logged-in admin sees them, who could run `docker logs` anyway.

## Input checks

- `host` in the deploy path: lower-cased, only `a-z 0-9 . -`. It goes into a Docker label filter and the Routing table, so nothing else is allowed.
- `env` names: letter or `_`, then letters, digits, `_` (`deploy::check_env`); anything else → `400` before any container starts.
- JSON bodies are parsed into typed structs; anything else is rejected by `axum` (`400` / `415` / `422`).
- Images are run by digest; there is no shell anywhere in the deploy path.

## Logging

- The API log has method, path, status and latency only; never headers (API key, cookie) or bodies (password).
- The Router's access log (only with `MINIPAAS_ACCESS_LOG`) has method, path and client IP.

## Gaps

Known and accepted for this project; listed so nobody assumes otherwise.

| Gap | Effect | Fix when needed |
|---|---|---|
| No TLS in minipaas | password, cookie and key travel in clear text beyond localhost | Put it behind Cloudflare Tunnel ([public URL](../guide/public-url.md)) or a TLS proxy; add `Secure` to the cookie; E1 (ACME) |
| No login rate limit | online password guessing is slowed only by argon2 | Count failures per IP, delay or lock |
| Both ports bind `127.0.0.1` | safe by default; exposing them is a deliberate step | — |
| One API key, one admin | no per-user rights or audit | Out of scope |
| Apps share the `bridge` network | one App can reach another by IP | Per-App networks (out of scope) |
| Any image the admin names is run | admin is fully trusted | — |
