# Constants

Every fixed number the routing and deploy algorithms use, and where it is set in the code.

| Value | Meaning | Where |
|---|---|---|
| 10 s | health check interval | `main.rs` (`start_health_checks(.., 10)`) |
| 3 s | health check timeout | `router/health.rs` |
| 100 ms / 60 s | Ready polling / limit during a deploy | `deploy.rs` `wait_ready` |
| 1 s | check whether a green container exited | `deploy.rs` `wait_ready` |
| 50 (1–500) | container log lines per request | `api.rs` `deployment_logs` |
| 50 ms / 30 s | drain polling / limit | `deploy.rs` `drain`, `run` |
| 3 s | `MINIPAAS_DRAIN=fixed` wait | `deploy.rs` `run` |
| 300 s | image pull limit | `docker.rs` `pull` |
| 1 s | most frequent pull `progress` event | `docker.rs` `pull` |
| 256 | SSE broadcast buffer | `main.rs` |
| 100 ms | pause after a failed `accept` on the Router port | `main.rs` `ACCEPT_RETRY` |
| 65536 | open files, two per proxied request | `minipaas.service` `LimitNOFILE` |
| 50 | rows in `GET /deployments` | `api.rs` `history` |
| 8 h | session lifetime | `auth.rs` `TTL`, cookie `Max-Age=28800` |
| 32 chars | minimum API key length | `main.rs` |
| 5 s | UI refresh of apps and history | `ui/src/App.tsx` |
