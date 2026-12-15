---
order: 1
---

# Installation

Build `minipaas` from source and start it on one Linux machine.

## Prerequisites

- Linux with Docker Engine. Docker Desktop does not work: the Router connects to container IPs on the `bridge` network, which Docker Desktop hides in a VM ([ADR 0002](../adr/0002-route-to-container-ip-on-bridge.md)).
- Rust with edition 2024 support (`cargo`).
- Node.js 20+ and npm, to build the admin UI.
- Your user can use Docker (`docker ps` works without `sudo`).

## 1. Build

The release binary embeds the UI, so build the UI first.

```sh
git clone https://github.com/SengathitBannavong/Mini-PaaS.git
cd Mini-PaaS/minipaas
(cd ui && npm ci && npm run build)
cargo build --release
```

The result is one file, `target/release/minipaas`: server, CLI and UI.

## 2. Set the secrets

```sh
export MINIPAAS_API_KEY=$(openssl rand -hex 32)
export MINIPAAS_ADMIN_HASH=$(read -rsp 'admin password: ' pw; echo "$pw" | target/release/minipaas hash-password)
```

- `MINIPAAS_API_KEY` is required, at least 32 characters. Scripts and the CLI use it.
- `MINIPAAS_ADMIN_HASH` is optional: without it the browser login is off.

## 3. Run

```sh
target/release/minipaas
```

| Address | What |
|---|---|
| `http://127.0.0.1:3000` | Router: your Apps, chosen by the `Host` header |
| `http://127.0.0.1:3001` | API and admin UI |

Open `http://127.0.0.1:3001/` and log in with the admin password. Both ports listen on `127.0.0.1` only.

## Next steps

- [Quick start](./quick-start.md): deploy your first App
- [Configuration](../reference/configuration.md): every environment variable and file
