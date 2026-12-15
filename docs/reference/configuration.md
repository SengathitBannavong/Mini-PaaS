# Configuration

Everything `minipaas` reads, and every file it writes. There is no config file: only environment variables.

## Environment variables

| Variable | Required | Default | Meaning |
|---|---|---|---|
| `MINIPAAS_API_KEY` | **yes** | — | API key for `Authorization: Bearer`. At least 32 characters, else the process exits. `openssl rand -hex 32` |
| `MINIPAAS_ADMIN_HASH` | no | unset = browser login off | argon2 PHC string of the admin password, from `minipaas hash-password` |
| `MINIPAAS_DB` | no | `minipaas.db` (working directory) | SQLite file for Deployment history; created if missing |
| `MINIPAAS_ACCESS_LOG` | no | off | Any value: log every request the Router proxies |

Read by the [CLI](./cli.md) only: `MINIPAAS_URL` (default `http://127.0.0.1:3001`) and `MINIPAAS_API_KEY`; both override the file `minipaas login` writes.

Used only by the benchmark (`bench/bench.sh` sets them):

| Variable | Meaning |
|---|---|
| `MINIPAAS_DRAIN` | `none`: remove blue right after the swap. `fixed`: wait 3 s. Unset: real draining (≤ 30 s) |
| `MINIPAAS_REPLICA_CPUS` | `cpuset` for App containers, e.g. `4-7`; unset = no limit |

## `.env` file

`minipaas` does not read `.env` itself; the shell loads it.

```sh
cd minipaas
cp .env.example .env          # .env is git-ignored
# fill in the values
set -a; . ./.env; set +a      # export everything in it
cargo run
```

Single-quote every value. The admin hash contains `$`; without quotes the shell replaces `$argon2id`, `$v`, … with nothing and login fails.

```sh
MINIPAAS_API_KEY='3f9c…'
MINIPAAS_ADMIN_HASH='$argon2id$v=19$m=19456,t=2,p=1$…$…'
```

## Command line

| Command | Does |
|---|---|
| `minipaas` | Run router + control plane |
| `minipaas hash-password` | Read one line from stdin, print its argon2 hash, exit |

## Ports

Fixed in `main.rs`; both bind to localhost only.

| Address | Serves |
|---|---|
| `127.0.0.1:3000` | Router: traffic to the Apps, by `Host` |
| `127.0.0.1:3001` | Control plane API + admin UI |
| `localhost:5173` | Vite dev server (development only), forwards API paths to `:3001` |

## Docker

- Connects with `bollard`'s local defaults: `DOCKER_HOST` if set, else `/var/run/docker.sock`. The user needs access to it.
- Containers it creates carry `minipaas.*` labels (`host`, `port`, `health_path`, `env_keys`, `deployment`; [ADR 0003](../adr/0003-docker-labels-are-the-source-of-truth.md)). Do not put them on other containers.
- Containers keep running when `minipaas` stops; the next start picks them up. Remove all: `docker ps -aq --filter label=minipaas.host | xargs -r docker rm -f`.

## Files

| Path | Written by | Contents |
|---|---|---|
| `$MINIPAAS_DB` (`minipaas.db`) | `minipaas` | Deployment history (git-ignored: `*.db`) |
| `minipaas/ui/dist/` | `npm run build` | Built UI; embedded into release builds (git-ignored) |
| `~/.config/minipaas/credentials` | `minipaas login` | API URL and key for the CLI, mode 0600; `minipaas logout` deletes it |
| `minipaas/.env` | you | Local settings (git-ignored) |
| `minipaas/.env.example` | repo | Template for `.env` |
