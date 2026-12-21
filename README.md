# Mini PaaS

A single-node Platform-as-a-Service: give it a Docker image and a domain name, and it runs the image as an app and routes HTTP traffic to it, also while switching to a new version, without dropping requests.

The core is an ingress **router written from scratch** in Rust (`tokio` + `hyper`). The goal is to understand how platforms work and to **measure** a version switch, compared with Nginx (`nginx -s reload`) and Traefik.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/images/architecture-dark.png">
  <img alt="Mini PaaS architecture: visitors reach the Router, which proxies to app Replicas by Host; the control plane deploys through Docker, records history in SQLite and swaps the Route; the health checker probes Replicas" src="assets/images/architecture.png">
</picture>

Blue = request path, solid = always running, dashed = during a deploy. How it works: [ARCHITECTURE.md](ARCHITECTURE.md).

University project (Project III, IT3940, HUST): [proposal](proposal/proposal.md), progress in [milestones](https://github.com/SengathitBannavong/Mini-PaaS/milestones).

## Quickstart

Needs Linux x86_64 with Docker Engine (not Docker Desktop: [ADR 0002](docs/adr/0002-route-to-container-ip-on-bridge.md)).

### Install with systemd

The binary holds the server, the admin UI and the CLI. Each `v*` tag publishes it on [Releases](https://github.com/SengathitBannavong/Mini-PaaS/releases) (needs glibc 2.34+).

```sh
v=v1.0.0; name=minipaas-$v-linux-x86_64
curl -fLO https://github.com/SengathitBannavong/Mini-PaaS/releases/download/$v/$name.tar.gz
curl -fLO https://github.com/SengathitBannavong/Mini-PaaS/releases/download/$v/SHA256SUMS
sha256sum -c SHA256SUMS && tar xzf $name.tar.gz
sudo install $name/minipaas /usr/local/bin/
sudo install -m 644 $name/minipaas.service /etc/systemd/system/

# secrets: root-only file, never in shell history
read -rsp 'admin password: ' pw; echo
sudo install -d -m 700 /etc/minipaas
{ echo "MINIPAAS_API_KEY=$(openssl rand -hex 32)"
  echo "MINIPAAS_ADMIN_HASH='$(printf %s "$pw" | minipaas hash-password)'"; } | sudo tee /etc/minipaas/env >/dev/null
unset pw; sudo chmod 600 /etc/minipaas/env

sudo systemctl daemon-reload && sudo systemctl enable --now minipaas
sudo sed -n 's/^MINIPAAS_API_KEY=//p' /etc/minipaas/env | minipaas login   # CI: sudo grep API_KEY /etc/minipaas/env
```

Router on `127.0.0.1:3000`, API and admin UI on `127.0.0.1:3001`. History lives in `/var/lib/minipaas/`, so routes come back after a reboot. Logs: `journalctl -u minipaas`. The service runs as a throwaway user in the `docker` group; that group is root-equivalent, so keep the API key secret.

### Deploy from the command line

```sh
minipaas login                                       # paste the API key (not echoed)
minipaas deploy app.localhost traefik/whoami:latest --replicas 2
curl -H 'Host: app.localhost' http://127.0.0.1:3000/ # through the router
```

Every command (`apps`, `logs`, `history`, `rollback`, `delete`): [CLI](docs/reference/cli.md). The same over HTTP: [API](docs/reference/api.md). Other settings: [configuration](docs/reference/configuration.md).

### Other ways to run it

<details>
<summary>Docker image</summary>

```sh
cd minipaas && docker build -f Dockerfile.release -t minipaas:1.0.0 .
read -rsp 'admin password: ' pw; echo
export MINIPAAS_ADMIN_HASH=$(printf %s "$pw" | docker run --rm -i minipaas:1.0.0 hash-password); unset pw
export MINIPAAS_API_KEY=$(openssl rand -hex 32)
docker run -d --name minipaas --restart unless-stopped --network host \
  -v /var/run/docker.sock:/var/run/docker.sock -v minipaas:/data \
  -e MINIPAAS_API_KEY -e MINIPAAS_ADMIN_HASH minipaas:1.0.0
docker exec -e MINIPAAS_API_KEY minipaas minipaas deploy whoami.localhost traefik/whoami:latest --port 80
```

- `-e NAME` without a value reads it from your shell, so secrets stay out of `ps`.
- `--network host`: the router reaches Replicas by their bridge IP. Fedora / RHEL (SELinux): add `--security-opt label=disable`.
- The `/data` volume keeps the history across restarts.

</details>

<details>
<summary>Build from source</summary>

Needs Rust 2024 and Node.js 20+.

```sh
cd minipaas
(cd ui && npm ci && npm run build)        # the release binary embeds ui/dist
cargo build --release
export MINIPAAS_API_KEY=$(openssl rand -hex 32)
export MINIPAAS_ADMIN_HASH=$(read -rsp 'admin password: ' pw; echo "$pw" | target/release/minipaas hash-password)
target/release/minipaas
```

Dev setup with hot reload: [development](docs/guide/development.md).

</details>

### When a deploy fails

The running Version keeps serving. The UI shows the failing step and why, e.g. `container … exited with code 1` or `not Ready within 60s: GET /api on http://172.17.0.2:4000` (check the health path and port). Press **50 dòng cuối** on the failed deploy to read the app's own log; it stays readable until the next deploy of that host. minipaas does not store it, because apps print secrets in errors.

## Status

- [x] M1 Host router · M2 control plane · M3 health checks + load balancing · M4 blue-green + draining · M5 benchmark ([results](bench/results/)) · M7 auth · CLI
- [ ] M6 admin UI (works; closing) · stretch: TLS, public demo URL

Limits by design: one node, stateless HTTP/1.1 apps only (databases run outside: [databases](docs/guide/databases.md)), no WebSocket. All docs: [docs/](docs/index.md).

## License

[MIT](LICENSE)
