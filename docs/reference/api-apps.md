# API: Apps

Deploy an image for a host, list Apps, read one App and remove it. Authentication and the endpoint list: [API](./api.md).

## `POST /apps/{host}/deploy`

Start a Deployment: pull, start green, wait Ready, swap the Route, drain blue ([Deployments](../concepts/deployments.md)).

**Path:** `host`, the domain the App answers on, e.g. `app.localhost`. Lower-cased; only `a-z 0-9 . -`.

**Query:** `wait=true` answers when the Deployment has finished. Default: answer at once with `202`.

**Body:**

| Field | Type | Required | Default |
|---|---|---|---|
| `image` | string | yes | — must be pullable from a registry without login ([images](../guide/images.md); the Version is its digest). No tag means `:latest` |
| `port` | integer | no | the image's single `EXPOSE` port |
| `health_path` | string | no | `/` |
| `replicas` | integer 1–255 | no | `1` (`0` is treated as `1`) |
| `env` | object `{"NAME": "value" \| null}` | no | **Changes** to the App's env: `"value"` sets, `null` removes; every name not listed keeps the serving Version's value (omitted = keep all). Set in every Replica. Names: letter or `_`, then letters, digits, `_`. Values are kept only by Docker ([security](../concepts/security#environment-variables-of-apps)) |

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

# next Version: change one, remove one, keep the rest
     -d '{"image":"myorg/api:1.5","env":{"LOG_LEVEL":"debug","OLD_FLAG":null}}'
```

To roll back, deploy an earlier digest: `"image": "myorg/api@sha256:…"` (from `/deployments`), or `minipaas rollback` ([cli.md](./cli.md)).

## `GET /apps`

Every App that has a Route. Order is not fixed.

`200`:

```json
[
  {
    "host": "app.localhost",
    "health_path": "/",
    "replicas": [
      {"url": "http://172.17.0.4:80", "ready": true},
      {"url": "http://172.17.0.5:80", "ready": false}
    ],
    "port": 80,
    "env_keys": ["DATABASE_URL", "LOG_LEVEL"],
    "current": {"id": 4, "image": "traefik/whoami:latest", "digest": "traefik/whoami@sha256:c471…", "status": "succeeded", "…": "…"},
    "last": {"id": 5, "status": "failed", "…": "…"}
  }
]
```

| Field | Note |
|---|---|
| `replicas[].ready` | last health check result (every 10 s) |
| `port`, `env_keys` | from the labels of the newest running container; `env_keys` are names only, never values. `null` / `[]` if Docker cannot be reached |
| `current` | last **succeeded** Deployment of this host (the Version that serves), same shape as [`/deployments`](./api-deployments.md); `null` if none is recorded |
| `last` | last Deployment of this host, any status |


## `GET /apps/{host}`

One App, same object as in [`GET /apps`](#get-apps). `404 no such app` if the host has no Route (never deployed, every deploy failed, or deleted).

## `DELETE /apps/{host}`

Remove the Route (the host answers `404`), then every container of the host; in-flight requests are cut. The history stays and gets a `removed` row (not sent over SSE).

| Status | When |
|---|---|
| `204 No Content` | removed |
| `400 Bad Request` | bad host |
| `404 Not Found` | no Route and no containers for this host |
| `409 Conflict` | a Deployment is running (it would recreate what is removed) |
| `500` | Docker error; the Route may already be gone, run it again |
