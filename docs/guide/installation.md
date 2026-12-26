---
order: 1
---

# Installation

Install `minipaas` on one Linux machine as a systemd service, upgrade or remove it, or build it from source.

## Prerequisites

- Linux x86_64 with Docker Engine. Docker Desktop does not work: the Router connects to container IPs on the `bridge` network, which Docker Desktop hides in a VM ([ADR 0002](../adr/0002-route-to-container-ip-on-bridge.md)).
- For the release binary: glibc 2.34 or newer (`ldd --version`), e.g. Ubuntu 22.04, Debian 12, Fedora 35, RHEL 9.

## Install a release with systemd

Each `v*` tag publishes a tarball on GitHub Releases with the binary (server, CLI and UI in one file) and `minipaas.service`.

```sh
v=v1.0.2; name=minipaas-$v-linux-x86_64
curl -fLO https://github.com/SengathitBannavong/Mini-PaaS/releases/download/$v/$name.tar.gz
curl -fLO https://github.com/SengathitBannavong/Mini-PaaS/releases/download/$v/SHA256SUMS
sha256sum -c SHA256SUMS && tar xzf $name.tar.gz
sudo install $name/minipaas /usr/local/bin/
sudo install -m 644 $name/minipaas.service /etc/systemd/system/
```

### Set the secrets

The service reads them from `/etc/minipaas/env`, readable by root only.

```sh
read -rsp 'admin password: ' pw; echo
sudo install -d -m 700 /etc/minipaas
{ echo "MINIPAAS_API_KEY=$(openssl rand -hex 32)"
  echo "MINIPAAS_ADMIN_HASH='$(printf %s "$pw" | minipaas hash-password)'"; } | sudo tee /etc/minipaas/env >/dev/null
unset pw; sudo chmod 600 /etc/minipaas/env
```

- `MINIPAAS_API_KEY` is required, at least 32 characters. Scripts, CI and the CLI use it; read it with `sudo grep API_KEY /etc/minipaas/env`.
- `MINIPAAS_ADMIN_HASH` is optional: without it the browser login is off. Keep the single quotes, the hash contains `$`.

### Start

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now minipaas
journalctl -u minipaas -f
# log the CLI in without showing the key
sudo sed -n 's/^MINIPAAS_API_KEY=//p' /etc/minipaas/env | minipaas login
```

The unit runs `minipaas` as a throwaway user (`DynamicUser`) in the `docker` group and keeps the history in `/var/lib/minipaas/minipaas.db`. Membership in `docker` is root-equivalent, so the API key is what protects the machine.

## Upgrade

Install the new binary and unit file over the old ones and restart the service.

```sh
v=v1.0.2; name=minipaas-$v-linux-x86_64
curl -fLO https://github.com/SengathitBannavong/Mini-PaaS/releases/download/$v/$name.tar.gz
curl -fLO https://github.com/SengathitBannavong/Mini-PaaS/releases/download/$v/SHA256SUMS
sha256sum -c SHA256SUMS && tar xzf $name.tar.gz
sudo install $name/minipaas /usr/local/bin/
sudo install -m 644 $name/minipaas.service /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl restart minipaas
```

- Apps keep running: their containers are not children of `minipaas`, and on start it routes to them again (`recover`, see [Deployments](../concepts/deployments.md)). The Router does not answer for the second the restart takes.
- The database upgrades itself when it opens.
- A Deployment running during the restart is marked `interrupted`, and admin sessions end (they live in memory).
- Upgrading from v1.0.0: do not reboot the machine first. That version removes the stopped containers at start-up instead of starting them.
- Own changes to the unit file are overwritten; keep them in `sudo systemctl edit minipaas`.

## Uninstall

```sh
minipaas logout                            # removes ~/.config/minipaas/credentials
sudo systemctl disable --now minipaas
sudo rm /usr/local/bin/minipaas /etc/systemd/system/minipaas.service
sudo systemctl daemon-reload
sudo rm -r /etc/minipaas /var/lib/minipaas /var/lib/private/minipaas
```

`DynamicUser` keeps the state in `/var/lib/private/minipaas`, with `/var/lib/minipaas` as a link to it. The Apps' containers stay; to remove them too:

```sh
docker rm -f $(docker ps -aq --filter label=minipaas.host)
```

## Build from source

Needs Rust with edition 2024 support, Node.js 20+, and a user that can run `docker ps` without `sudo`. The release binary embeds the UI, so build the UI first.

```sh
git clone https://github.com/SengathitBannavong/Mini-PaaS.git
cd Mini-PaaS/minipaas
(cd ui && npm ci && npm run build)
cargo build --release
export MINIPAAS_API_KEY=$(openssl rand -hex 32)
export MINIPAAS_ADMIN_HASH=$(read -rsp 'admin password: ' pw; echo "$pw" | target/release/minipaas hash-password)
target/release/minipaas
```

A Docker image (`Dockerfile.release`) also exists; see the README.

## Addresses

| Address | What |
|---|---|
| `http://127.0.0.1:3000` | Router: your Apps, chosen by the `Host` header |
| `http://127.0.0.1:3001` | API and admin UI |

Open `http://127.0.0.1:3001/` and log in with the admin password. Both ports listen on `127.0.0.1` only.

## Next steps

- [Quick start](./quick-start.md): deploy your first App
- [Configuration](../reference/configuration.md): every environment variable and file
