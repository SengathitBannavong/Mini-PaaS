# Control plane API

Base URL: `http://127.0.0.1:3001`. All bodies are JSON unless noted. Code: `minipaas/src/control/api.rs`.

## Authentication

Endpoints marked 🔒 accept **either**:

| Who | How |
|---|---|
| Browser (admin UI) | Cookie `minipaas_session`, set by `POST /login` |
| curl, CI, `bench.sh` | Header `Authorization: Bearer <MINIPAAS_API_KEY>` |

Missing or wrong → `401` with an empty body. The session cookie is checked first. Details: [security.md](security.md).

## Summary

| Method | Path | Auth | Purpose |
|---|---|---|---|
| `POST` | [`/apps/{host}/deploy`](#post-appshostdeploy) | 🔒 | Deploy an image for a host |
| `GET` | [`/apps`](#get-apps) | 🔒 | Routing table: Apps and their Replicas |
| `GET` | [`/deployments`](#get-deployments) | 🔒 | Last 50 Deployments |
| `GET` | [`/deployments/{id}/events`](#get-deploymentsidevents) | 🔒 | Recorded progress log of one Deployment |
| `GET` | [`/events`](#get-events) | 🔒 | Live Deployment progress (SSE) |
| `POST` | [`/login`](#post-login) | — | Browser login with the admin password |
| `POST` | [`/logout`](#post-logout) | — | End the browser session |
| `GET` | [any other path](#admin-ui) | — | Admin UI (static files) |

## `POST /apps/{host}/deploy`

Start a Deployment: pull, start green, wait Ready, swap the Route, drain blue ([algorithms §6](algorithms.md#6-deployment-blue-green)).

**Path:** `host`, the domain the App answers on, e.g. `app.localhost`. Lower-cased; only `a-z 0-9 . -`.

**Query:** `wait=true` answers when the Deployment has finished. Default: answer at once with `202`.

**Body:**

| Field | Type | Required | Default |
|---|---|---|---|
| `image` | string | yes | — must be pullable from a registry (the Version is its digest). No tag means `:latest` |
| `port` | integer | no | the image's single `EXPOSE` port |
| `health_path` | string | no | `/` |
| `replicas` | integer 1–255 | no | `1` (`0` is treated as `1`) |
| `env` | object `{"NAME": "value"}` | no | none. Set in every Replica. Names: letter or `_`, then letters, digits, `_`. Not stored: send it again on the next deploy ([security](security.md#environment-variables-of-apps)) |

**Responses:**

| Status | When | Body |
|---|---|---|
| `202 Accepted` | started (no `wait`) | `{"id": 7}`: follow it on `/events` |
| `200 OK` | `wait=true`, succeeded | `DeployRes`, below |
| `400 Bad Request` | bad host, bad env name (`bad env name "A-B"`), or body is not valid JSON | text |
| `401 Unauthorized` | no valid session or key | empty |
| `409 Conflict` | another Deployment is running | `another deploy is running` |
| `415 Unsupported Media Type` | missing `Content-Type: application/json` | text |
| `422 Unprocessable Entity` | JSON is valid but a field is missing or has the wrong type | text |
| `500 Internal Server Error` | `wait=true` and the Deployment failed (pull, start, not Ready in 60 s, …); or the DB insert failed | error message (text) |

`DeployRes`:

```json
{
  "digest": "localhost:5000/testapp@sha256:1209bc80…",
  "replicas": ["http://172.17.0.4:8080"],
  "pull_ms": 87, "start_ms": 221, "ready_ms": 286, "drain_ms": 51,
  "cut": 0
}
```

`cut` = In-flight requests on blue still running when the 30 s drain limit ended (they failed).

```sh
curl -X POST "http://127.0.0.1:3001/apps/app.localhost/deploy?wait=true" \
     -H "Authorization: Bearer $MINIPAAS_API_KEY" -H 'Content-Type: application/json' \
     -d '{"image":"traefik/whoami:latest","replicas":2}'

curl -X POST "http://127.0.0.1:3001/apps/app.localhost/deploy" \
     -H "Authorization: Bearer $MINIPAAS_API_KEY" -H 'Content-Type: application/json' \
     -d '{"image":"myorg/api:1.4","env":{"DATABASE_URL":"postgres://…","LOG_LEVEL":"info"}}'
```

## `GET /apps`

The Routing table as the Router sees it now.

`200`:

```json
[
  {
    "host": "app.localhost",
    "health_path": "/",
    "replicas": [
      {"url": "http://172.17.0.4:80", "ready": true},
      {"url": "http://172.17.0.5:80", "ready": false}
    ]
  }
]
```

Order is not fixed. `ready` is the last health check result (every 10 s).

## `GET /deployments`

Last 50 Deployments, newest first.

`200`:

```json
[
  {
    "id": 3, "host": "app.localhost", "image": "localhost:5000/testapp:nope",
    "digest": null, "status": "failed",
    "error": "Docker responded with status code 404: …",
    "started_at": "2026-12-02T11:57:55.413Z", "finished_at": "2026-12-02T11:57:55.427Z"
  }
]
```

| Field | Note |
|---|---|
| `status` | `running`, `succeeded` or `failed` |
| `digest` | `null` if the pull failed |
| `error` | `null` on success; `interrupted` if minipaas stopped during the Deployment |
| `started_at`, `finished_at` | UTC ISO 8601; `finished_at` is `null` while running |

## `GET /deployments/{id}/events`

Every progress event of Deployment `id`, oldest first, in the same shape as [`/events`](#get-events). Kept in SQLite, so it survives a reload and a restart. Unknown id → `200 []`.

```json
[
  {"id": 2, "host": "app.localhost", "step": "pulling", "detail": "traefik/whoami", "at": "2026-12-02T16:34:07.120Z"},
  {"id": 2, "host": "app.localhost", "step": "failed", "detail": "not Ready within 60s: …", "at": "2026-12-02T16:35:10.301Z"}
]
```

## `GET /events`

Server-Sent Events (`Content-Type: text/event-stream`). One `data:` line per event, a JSON object:

```
data: {"id":1,"host":"app.localhost","step":"pulling","detail":"localhost:5000/testapp:v1","at":"2026-12-02T16:34:07.120Z"}
```

`at` is the server time (UTC) the step started.

| `step` | `detail` |
|---|---|
| `pulling` | image as requested |
| `starting` | digest |
| `waiting_ready` | green Replica URLs, comma-separated |
| `draining` | `traffic is on the new Version` |
| `succeeded` | empty |
| `failed` | error message |

- Every Deployment ends with exactly one `succeeded` or `failed`.
- A listener gets only events sent after it connected; the past is in `GET /deployments/{id}/events`.
- A keep-alive comment is sent every 15 s.

```sh
curl -N -H "Authorization: Bearer $MINIPAAS_API_KEY" http://127.0.0.1:3001/events
```

Browser: `new EventSource('/events')` (same origin, the cookie is sent).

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
