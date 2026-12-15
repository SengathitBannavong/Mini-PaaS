# API: Deployments and events

Deployment history, one Deployment, its container log and progress log, and live progress over SSE. Authentication and the endpoint list: [API](./api.md).

## `GET /deployments`

Last 50 Deployments, newest first. `?host=app.localhost` = only that App's.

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
| `status` | `running`, `succeeded`, `failed`, or `removed` (the App was deleted; not a deploy) |
| `digest` | `null` if the pull failed |
| `error` | `null` on success; `interrupted` if minipaas stopped during the Deployment |
| `started_at`, `finished_at` | UTC ISO 8601; `finished_at` is `null` while running |

## `GET /deployments/{id}`

One Deployment, same object as in [`/deployments`](#get-deployments). Unknown id → `404`.

## `GET /deployments/{id}/logs`

stdout + stderr of the containers this Deployment started (label `minipaas.deployment`), read from Docker on each call. **Never stored** by minipaas.

**Query:** `lines` (default 50, 1–500); `from=start` for the first lines, anything else for the last lines.

`200`:

```json
[{"container": "b69d0e4809f3", "status": "Exited (1) 5 seconds ago",
  "lines": ["2026-12-03T09:24:51.150Z ❌ Missing required environment variable MONGODB_URI"]}]
```

`404` when its containers are gone (replaced by a later Version, App deleted). A **failed** Deployment's containers stay stopped until the next deploy of the host, so its log can be read.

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

```text
data: {"id":1,"host":"app.localhost","step":"pulling","detail":"localhost:5000/testapp:v1","at":"2026-12-02T16:34:07.120Z"}
```

`at` is the server time (UTC) the step started.

| `step` | `detail` |
|---|---|
| `pulling` | image as requested |
| `starting` | digest |
| `waiting_ready` | `GET <health_path> on <green Replica URLs, comma-separated>` |
| `draining` | `traffic is on the new Version` |
| `succeeded` | empty |
| `failed` | error message |
| `progress` | live only, while `pulling`: `3/7 layers · 45.2/120.0 MB`, at most once a second. **Not recorded**: absent from `/deployments/{id}/events` |

- Every Deployment ends with exactly one `succeeded` or `failed`.
- A listener gets only events sent after it connected; the past is in `GET /deployments/{id}/events`.
- A keep-alive comment is sent every 15 s.

```sh
curl -N -H "Authorization: Bearer $MINIPAAS_API_KEY" http://127.0.0.1:3001/events
```

Browser: `new EventSource('/events')` (same origin, the cookie is sent).
