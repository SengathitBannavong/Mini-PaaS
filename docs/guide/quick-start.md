---
order: 2
---

# Quick start

Deploy a web app, open it through the Router, and switch it to a new Version, in about five minutes.

## Prerequisites

- `minipaas` running, see [Installation](./installation.md).
- A second terminal in `minipaas/`.

## 1. Log in the CLI

```sh
target/release/minipaas login
```

Paste the value of `MINIPAAS_API_KEY` when asked; it is not echoed. The CLI saves it in `~/.config/minipaas/credentials` (mode 0600).

## 2. Deploy an App

```sh
target/release/minipaas deploy app.localhost traefik/whoami:latest
```

The CLI prints each step (`pulling`, `starting`, `waiting_ready`, `draining`, `succeeded`) and exits with code 0.

## 3. Open it through the Router

```sh
curl -H 'Host: app.localhost' http://127.0.0.1:3000/
```

`*.localhost` names resolve to `127.0.0.1` in most browsers, so `http://app.localhost:3000/` works there too.

## 4. Switch to a new Version

```sh
target/release/minipaas deploy app.localhost traefik/whoami:latest --replicas 2
target/release/minipaas apps
target/release/minipaas history app.localhost
```

The new containers start next to the old one. Traffic moves when they are Ready, and the old one finishes its running requests before it is removed.

## If a deploy fails

The running Version keeps serving. The CLI prints the failing step and exits with code 1, for example `not Ready within 60s` (check `--health` and `--port`). Read the App's own log with the id it prints:

```sh
target/release/minipaas logs '#3'
```

## Next steps

- [Deployments](../concepts/deployments.md): what happens during a switch
- [CLI](../reference/cli.md): every command and flag
