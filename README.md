# Mini PaaS

A single-node Platform-as-a-Service: give it a Docker image and a domain name, and it runs the image as an app and routes HTTP traffic to it, also while switching to a new version, without dropping requests.

The core is an ingress **router written from scratch** in Rust (`tokio` + `hyper`). The goal is to understand how platforms work and to **measure** a version switch, compared with Nginx (`nginx -s reload`) and Traefik.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/architecture-dark.png">
  <img alt="Mini PaaS architecture: visitors reach the Router, which proxies to app Replicas by Host; the control plane deploys through Docker, records history in SQLite and swaps the Route; the health checker probes Replicas" src="docs/images/architecture.png">
</picture>

Blue = request path, solid = always running, dashed = during a deploy. How it works: [ARCHITECTURE.md](ARCHITECTURE.md).

University project (Project III, IT3940, HUST): [proposal](docs/proposal.md), progress in [milestones](https://github.com/SengathitBannavong/Mini-PaaS/milestones).

## Quickstart

Needs Linux with Docker Engine (not Docker Desktop: [ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)), Rust 2024, Node.js 20+.

```sh
cd minipaas
(cd ui && npm ci && npm run build)        # the release binary embeds ui/dist
cargo build --release
export MINIPAAS_API_KEY=$(openssl rand -hex 32)
export MINIPAAS_ADMIN_HASH=$(read -rsp 'admin password: ' pw; echo "$pw" | target/release/minipaas hash-password)
target/release/minipaas                   # router :3000, API + admin UI :3001
```

Open http://127.0.0.1:3001/ and log in. Other settings: [configuration](docs/configuration.md). Dev setup with hot reload: [development](docs/development.md).

### Deploy from the command line

```sh
API=http://127.0.0.1:3001; AUTH="Authorization: Bearer $MINIPAAS_API_KEY"

curl -X POST "$API/apps/app.localhost/deploy?wait=true" -H "$AUTH" -H 'Content-Type: application/json' \
     -d '{"image":"traefik/whoami:latest","replicas":2}'
curl -H 'Host: app.localhost' http://127.0.0.1:3000/      # through the router
```

Body fields (`port`, `health_path`, `env`, …) and every endpoint: [API](docs/api.md).

### When a deploy fails

The running Version keeps serving. The UI shows the failing step and why, e.g. `container … exited with code 1` or `not Ready within 60s: GET /api on http://172.17.0.2:4000` (check the health path and port). Press **50 dòng cuối** on the failed deploy to read the app's own log; it stays readable until the next deploy of that host. minipaas does not store it, because apps print secrets in errors.

## Status

- [x] M1 Host router · M2 control plane · M3 health checks + load balancing · M4 blue-green + draining · M5 benchmark ([results](bench/results/)) · M7 auth
- [ ] M6 admin UI (works; closing) · stretch: TLS, CLI, public demo URL

Limits by design: one node, stateless HTTP/1.1 apps only (databases run outside: [databases](docs/databases.md)), no WebSocket. All docs: [docs/](docs/README.md).

## License

[MIT](LICENSE)
