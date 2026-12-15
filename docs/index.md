# Mini PaaS

A single-node platform that runs a Docker image as a web app and switches to a new version without dropping requests.

You give it an image and a domain name. It pulls the image, starts it, waits until it answers, and sends the domain's traffic to it. Deploy a new version and it starts the new one next to the old one, moves traffic over, and lets requests still running on the old one finish first.

![Mini PaaS architecture: visitors reach the Router, which proxies to app Replicas by Host; the control plane deploys through Docker, records history in SQLite and swaps the Route](./images/architecture.png)

## Who it is for

- **Students and learners** who want to see how Heroku-style platforms work inside, in about 3,000 lines of Rust.
- **One admin on one Linux machine** with Docker. It is not multi-user and not highly available.

## The parts

| Part | Port | What it does |
|---|---|---|
| Router | `:3000` | Reads the `Host` header and forwards the request to a ready container of that app |
| Control plane | `:3001` | HTTP API and web UI: deploy, list apps, history, logs |
| Health checker | — | Calls each container's health path every 10 s; only healthy ones get traffic |
| SQLite | — | History of every deployment and its steps |

All four run in one process, `minipaas`. The words used in these pages (App, Version, Replica, Route) are defined in the [glossary](./CONTEXT).

## Quick start

Needs Linux with Docker Engine (not Docker Desktop), Rust and Node.js 20+.

```sh
cd minipaas
(cd ui && npm ci && npm run build)        # the release binary embeds the UI
cargo build --release
export MINIPAAS_API_KEY=$(openssl rand -hex 32)
target/release/minipaas                   # router :3000, API + UI :3001
```

In a second terminal, deploy an app and open it through the router:

```sh
target/release/minipaas login             # paste the API key
target/release/minipaas deploy app.localhost traefik/whoami:latest
curl -H 'Host: app.localhost' http://127.0.0.1:3000/
```

Deploy again with another image and the switch happens with no failed requests.

## Where to go next

- Run and configure it: [Configuration](./configuration), [Command line](./cli), [API](./api)
- Understand how it works: [Modules](./modules), [Algorithms](./algorithms), [Security](./security)
- See the numbers: [Benchmarking](./benchmarking) compares a version switch with Nginx and Traefik
- Why it is built this way: the decision records, starting with [ADR 0001](./adr/0001-router-and-control-plane-in-one-process)
