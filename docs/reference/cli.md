# Command line

The `minipaas` binary is also a client of the [API](./api.md). Code: `minipaas/src/cli.rs`. Every command except `serve` and `hash-password` needs the API URL and key.

## Log in once

```sh
minipaas login                      # API at http://127.0.0.1:3001; asks for the key without echo
minipaas login http://host:3001     # another URL
```

Saved in `~/.config/minipaas/credentials` (mode 0600). `MINIPAAS_URL` and `MINIPAAS_API_KEY` override the file (CI). `minipaas logout` deletes the file; it does not unset `MINIPAAS_API_KEY`.

## Commands

| Command | Does |
|---|---|
| `minipaas [serve]` | run the router (:3000) and the API + UI (:3001) |
| `minipaas apps` | every App: Ready Replicas, serving image, last Deployment status |
| `minipaas deploy <host> <image> [--port N] [--health PATH] [--replicas N] [--env-file FILE]` | start a Deployment and print its steps until it ends |
| `minipaas logs <host>` or `logs '#id'` `[--first] [-n LINES]` | container log of the serving Version, or of Deployment `#id` |
| `minipaas history [host]` | last 50 Deployments |
| `minipaas rollback <host> <id>` | deploy the digest Deployment `id` ran, with the App's current port, health path and Replica count |
| `minipaas delete <host>` | remove the App |
| `minipaas hash-password` | argon2 hash of stdin, for `MINIPAAS_ADMIN_HASH` |

- `--env-file`: one `NAME=value` per line, `#` comments. Values go only in the request body; nothing prints them.
- `deploy` follows the Deployment by polling `/deployments/{id}/events` every 300 ms, not SSE: a stream opened after the POST would miss the first steps.
- Quote `'#id'` in a shell (`#` starts a comment); `rollback` also takes the bare number.

Exit code `1` when the command fails, a failed Deployment included, so a CI step fails with it:

```sh
minipaas deploy api.example.com "ghcr.io/me/api@$DIGEST" --env-file prod.env || exit 1
```
