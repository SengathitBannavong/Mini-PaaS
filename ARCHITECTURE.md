# Architecture

How Mini PaaS fits together. Details: [docs/](docs/index.md). **Bold** terms are defined in [the glossary](docs/concepts/glossary.md).

## Bird's-eye view

Diagram: [README](README.md). One Linux host with Docker Engine runs **one process** (`minipaas`) with two parts that share the **Routing table** in memory ([ADR 0001](docs/adr/0001-router-and-control-plane-in-one-process.md)):

| Part | Port | Job |
|---|---|---|
| **Router** | `3000` | Find the **Route** for the request's `Host`, forward to a **Ready** **Replica** (round-robin) |
| **Control plane** | `3001` | API (`axum`) + admin UI: deploy images through Docker (`bollard`), swap Routes, history in SQLite, progress over SSE |

Replicas are containers on Docker's `bridge` network, reached by IP ([ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)). Their labels are the source of truth for what runs ([ADR 0003](docs/adr/0003-docker-labels-are-the-source-of-truth.md)).

## Request path (Router)

`main.rs` `handle_request`, one `tokio` task per connection, `hyper` HTTP/1.1:

1. Request middleware (access log if `MINIPAAS_ACCESS_LOG`, `X-Gateway`).
2. Find the Route by `Host` (port stripped, lower-cased). None → `404`.
3. Round-robin over its Ready Replicas. None → `503`.
4. Attach an **In-flight** guard to the response body ([algorithms](docs/concepts/routing.md#3-in-flight-counting)).
5. Forward with a pooled client: path and headers unchanged, hop-by-hop removed, `X-Forwarded-For` set. Unreachable → `502`.
6. Response middleware in reverse order.

## Routing table

```
Router
└── RwLock<HashMap<host, Arc<Route>>>
    └── Route { host, health_path, RwLock<Vec<Backend>>, round-robin counter: AtomicUsize }
        └── Backend { url, healthy, in_flight: Arc<AtomicUsize> }      (Backend = Replica)
```

- A request clones the `Arc<Route>` under a short read lock and works on that snapshot. `Router::set_route` builds a new `Route` and swaps the `Arc`, so a request sees the old Route or the new one, never a mix.
- Swaps are per host. Nothing today changes several hosts at once.
- On start the control plane rebuilds the table from the labels of running containers; after a reboot, when none runs, it starts the containers of each host's last succeeded Deployment (`deploy::recover`, [ADR 0003](docs/adr/0003-docker-labels-are-the-source-of-truth.md)).

## Health checks

Every 10 s, `GET <health_path>` on each Replica; Ready only on `2xx` within 3 s. A deploy uses the same check every 100 ms to decide when green is Ready.

## Deploy and Version switch

![Blue-green version switch](assets/images/version-switch.svg)

`POST /apps/{host}/deploy` → `deploy::start` → `deploy::run` in its own task:

| Step | What happens | On failure |
|---|---|---|
| `pulling` | Pull the image (≤ 300 s), read its **digest** and port | Deployment `failed`, nothing changed |
| `starting` | Start the green containers, labelled with host, port, health path, env names, Deployment id | Green stopped |
| `waiting_ready` | All green Replicas pass the health check within 60 s; a container that exits fails it at once | Green stopped (its log stays readable); blue keeps serving |
| `draining` | **Swap the Route** to green, wait until blue has 0 In-flight requests (≤ 30 s) | — |
| `succeeded` | Remove blue, record the result | — |

One Deployment at a time (a second gets `409`). It runs in its own task, so a disconnected client does not stop it. Deployments cut by a restart are marked `interrupted`.

Algorithms in detail: [routing](docs/concepts/routing.md) and [deployments](docs/concepts/deployments.md).

## API, auth, files

- Endpoints: [API reference](docs/reference/api.md). Browser: admin password (argon2) → `HttpOnly` session cookie. curl / CI: `Authorization: Bearer <API key>` ([security](docs/concepts/security.md), [ADR 0004](docs/adr/0004-session-cookie-plus-api-key.md)).
- Which file does what: [docs/modules.md](docs/reference/modules.md). The code says `Backend` where the docs say **Replica**.

## Invariants

These must stay true; break one only with a new ADR.

- A request sees either the old Route or the new one, never a mix.
- The Routing table changes only after the new Version is **Ready**.
- A failed deploy never affects the Version currently serving.
- At most one Deployment runs at a time.
- The router never strips a path prefix or rewrites the path, and never forwards hop-by-hop headers.
- Secrets (API key, password, session token) never appear in logs or in the UI bundle.

## Limitations

- Single node; if the process crashes, router and control plane both go down ([ADR 0001](docs/adr/0001-router-and-control-plane-in-one-process.md)).
- Linux only: the router reaches containers by IP, which Docker Desktop (Mac/Windows) does not allow ([ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)).
- Apps share Docker's `bridge` network and can reach each other by IP.
- HTTP/1.1 only, no TLS, no WebSocket or other protocol upgrades.
- **Stateless HTTP apps only**: no volumes, and each deploy replaces the containers. Databases run outside: [docs/databases.md](docs/guide/databases.md).
- Requests longer than the 30 s drain window are cut during a Version switch.
- No connection limit of its own: the open-file limit (`LimitNOFILE`) is the ceiling. At the limit new connections wait or get `502`; the process keeps running.
- Sessions live in memory: a restart logs the admin out. One admin account.
- Out of scope: building images from source, private registries, automatic rollback after a switch, multi-tenant isolation, path-prefix routing, multiple users.
