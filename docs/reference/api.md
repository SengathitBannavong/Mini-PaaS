# Control plane API

Base URL: `http://127.0.0.1:3001`. All bodies are JSON unless noted. Code: `minipaas/src/control/api.rs`.

## Authentication

Endpoints marked 🔒 accept **either**:

| Who | How |
|---|---|
| Browser (admin UI) | Cookie `minipaas_session`, set by `POST /login` |
| curl, CI, `bench.sh` | Header `Authorization: Bearer <MINIPAAS_API_KEY>` |

Missing or wrong → `401` with an empty body. The session cookie is checked first. Details: [security.md](../concepts/security.md).

## Summary

| Method | Path | Auth | Purpose |
|---|---|---|---|
| `POST` | [`/apps/{host}/deploy`](./api-apps.md) | 🔒 | Deploy an image for a host |
| `GET` | [`/apps`](./api-apps.md) | 🔒 | Every App: Replicas, serving Version, env names, last Deployment |
| `GET` | [`/apps/{host}`](./api-apps.md) | 🔒 | One App |
| `DELETE` | [`/apps/{host}`](./api-apps.md) | 🔒 | Remove an App: Route and containers |
| `GET` | [`/deployments`](./api-deployments.md) | 🔒 | Last 50 Deployments, optionally of one App |
| `GET` | [`/deployments/{id}`](./api-deployments.md) | 🔒 | One Deployment |
| `GET` | [`/deployments/{id}/logs`](./api-deployments.md) | 🔒 | Container log of a Deployment's Replicas (from Docker) |
| `GET` | [`/deployments/{id}/events`](./api-deployments.md) | 🔒 | Recorded progress log of one Deployment |
| `GET` | [`/events`](./api-deployments.md) | 🔒 | Live Deployment progress (SSE) |
| `POST` | [`/login`](#post-login) | — | Browser login with the admin password |
| `POST` | [`/logout`](#post-logout) | — | End the browser session |
| `GET` | [any other path](#admin-ui) | — | Admin UI (static files) |

## `POST /login`

Body: `{"password": "…"}`

| Status | When | Extra |
|---|---|---|
| `204 No Content` | password correct | `Set-Cookie: minipaas_session=<token>; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800` |
| `401 Unauthorized` | wrong password | — |
| `404 Not Found` | `MINIPAAS_ADMIN_HASH` not set: browser login is off | text |

## `POST /logout`

Always `204`. Removes the session on the server (if the cookie names one) and clears the cookie (`Max-Age=0`).

## Admin UI

Any other `GET` path serves the embedded UI: the file if it exists in `ui/dist`, else `index.html`. Files under `assets/` (hashed names) get `Cache-Control: public, max-age=31536000, immutable`, everything else `no-cache`. Not built → `404 UI not built: cd ui && npm run build`.

## Logging

Every API request is logged as `[api] --> METHOD path` and `[api] <-- status METHOD path (ms)`. Headers and bodies are never logged.
