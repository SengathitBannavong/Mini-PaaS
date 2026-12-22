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
| Router | `:3000` | Reads the `Host` header and forwards the request to a Ready container of that app |
| Control plane | `:3001` | HTTP API and web UI: deploy, list apps, history, logs |
| Health checker | — | Calls each container's health path every 10 s; only Ready ones get traffic |
| SQLite | — | History of every Deployment and its steps |

All four run in one process, `minipaas`. The words used in these pages (App, Version, Replica, Route) are defined in the [Glossary](./concepts/glossary.md).

## Start here

1. [Installation](./guide/installation.md): install `minipaas` as a systemd service, or build it.
2. [Quick start](./guide/quick-start.md): deploy an app and switch its version.
3. [Routing](./concepts/routing.md) and [Deployments](./concepts/deployments.md): how it works inside.

## Pages

| Section | Pages |
|---|---|
| Guide | [Installation](./guide/installation.md), [Quick start](./guide/quick-start.md), [Images](./guide/images.md), [Databases](./guide/databases.md), [Development](./guide/development.md), [Benchmarking](./guide/benchmarking.md), [Public URL](./guide/public-url.md), [Releasing](./guide/releasing.md) |
| Concepts | [Glossary](./concepts/glossary.md), [Routing](./concepts/routing.md), [Deployments](./concepts/deployments.md), [Security](./concepts/security.md) |
| Reference | [Configuration](./reference/configuration.md), [CLI](./reference/cli.md), [API](./reference/api.md), [Modules](./reference/modules.md), [Constants](./reference/constants.md) |

## Decisions (ADR)

| ADR | Decision |
|---|---|
| [0001](./adr/0001-router-and-control-plane-in-one-process.md) | Router and control plane in one process |
| [0002](./adr/0002-route-to-container-ip-on-bridge.md) | Route to the container IP on Docker's `bridge` network |
| [0003](./adr/0003-docker-labels-are-the-source-of-truth.md) | Docker labels are the source of truth; SQLite keeps history |
| [0004](./adr/0004-session-cookie-plus-api-key.md) | Browser session cookie + API key, no JWT |
| [0005](./adr/0005-async-deploy-sse-and-embedded-ui.md) | Async deploy with SSE progress; UI embedded in the binary |
| [0006](./adr/0006-app-env-kept-in-docker.md) | App env kept in Docker between deploys, not in SQLite |

## Post-mortems

Engineering record of bugs that were found and fixed: cause, fix, how it slipped through.

| Date | Bug |
|---|---|
| 2026-12-02 | [A deploy of an untagged image pulls every tag of the repository](./postmortems/2026-12-02-untagged-image-pulls-every-tag.md) (#39) |

## Keeping docs true

A behaviour change updates its doc in the same commit; numbers are copied from the code ([Constants](./reference/constants.md)); a new design decision gets the next ADR.
