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

Why both, and why not JWT: [ADR 0004](adr/0004-session-cookie-plus-api-key.md).

`require_auth` (`control/api.rs`) checks the session cookie first, then the API key. It guards `/apps`, `/apps/{host}/deploy`, `/deployments`, `/events`. `/login`, `/logout` and the UI files are public; the UI shows nothing without a login because its data calls are guarded.

## API key

- At least 32 characters, or the process refuses to start. Generate with `openssl rand -hex 32` (64 hex chars, 256 bits).
- Compared in constant time ([algorithms §11](algorithms.md#11-api-key-compare-constant-time)).
- Never shipped to the browser: the UI uses the session cookie only.
- Rotate: change the variable and restart. There is one key; every client must be updated.

## Admin password

- Create the hash: `minipaas hash-password`, type the password, press Enter. It prints a PHC string; put it in `MINIPAAS_ADMIN_HASH`.
- **argon2id**, crate defaults: 19 MiB memory, 2 iterations, 1 lane; 16-byte random salt per hash. Each guess costs that much memory and time, which is what makes a stolen hash slow to crack. Use a long password.
- The salt is stored inside the PHC string (`$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>`). It is not secret; it makes equal passwords hash differently and defeats precomputed tables. No pepper (server-side secret) is used.
- Checked on a blocking thread so a slow hash never stalls other requests.
- Change or reset: make a new hash, update the variable, restart. The plain password is never stored, so a forgotten one cannot be recovered, only replaced.
- In `.env`, single-quote the hash: it contains `$`, which the shell would expand.

## Sessions

- Token: 32 bytes from the OS random generator, hex (64 chars). Unguessable; never logged.
- Lifetime 8 h, enforced by the server (`Sessions::valid`), not only by the cookie's `Max-Age`.
- Kept in memory: a restart ends every session.
- Several sessions may exist at once (several browsers or devices). Logout ends only the current one.
- Cookie flags:

| Flag | Effect |
|---|---|
| `HttpOnly` | page scripts cannot read the token, so an XSS bug cannot steal it |
| `SameSite=Strict` | the browser does not send it on requests started by other sites (CSRF) |
| `Path=/`, `Max-Age=28800` | whole API, 8 h |
| no `Secure` | there is no HTTPS yet; add `; Secure` in `login()` when TLS exists |

## Environment variables of Apps

The deploy request may carry `env` (often passwords, tokens, database URLs).

- Passed straight to Docker as `NAME=value` for every Replica.
- **Never stored by minipaas**: not in SQLite, not in the API log, not in SSE events, not in `/deployments`. Checked by deploying `TOP_SECRET=…` and searching the log and the database.
- Still visible to anyone who can run `docker inspect` on the host: that is where Docker keeps it. Whoever has Docker access already controls the host.
- Not remembered between deploys: a new Version without `env` starts without it. If the App needs it to answer its health check, the deploy fails at `waiting_ready` and the running Version keeps serving.
- The admin UI shows the values in plain text while typing.

## Input checks

- `host` in the deploy path: lower-cased, only `a-z 0-9 . -`. It goes into a Docker label filter and the Routing table, so nothing else is allowed.
- `env` names: letter or `_`, then letters, digits, `_` (`deploy::env_list`); anything else → `400` before any container starts.
- JSON bodies are parsed into typed structs; anything else is rejected by `axum` (`400` / `415` / `422`).
- Images are run by digest; there is no shell anywhere in the deploy path.

## Logging

- The API log has method, path, status and latency only; never headers (API key, cookie) or bodies (password).
- The Router's access log (only with `MINIPAAS_ACCESS_LOG`) has method, path and client IP.

## Gaps

Known and accepted for this project; listed so nobody assumes otherwise.

| Gap | Effect | Fix when needed |
|---|---|---|
| No TLS | password, cookie and key travel in clear text beyond localhost | Put it behind a TLS proxy or Cloudflare Tunnel; add `Secure` to the cookie; E1 (ACME) |
| No login rate limit | online password guessing is slowed only by argon2 | Count failures per IP, delay or lock |
| Both ports bind `127.0.0.1` | safe by default; exposing them is a deliberate step | — |
| One API key, one admin | no per-user rights or audit | Out of scope |
| Apps share the `bridge` network | one App can reach another by IP | Per-App networks (out of scope) |
| Any image the admin names is run | admin is fully trusted | — |
