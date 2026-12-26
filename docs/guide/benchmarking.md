---
order: 6
---

# Benchmarking

How to measure a Version switch on Mini PaaS, Nginx and Traefik with `bench/bench.sh`, and where the results go.

## Requirements

Linux, Docker, Rust, [vegeta](https://github.com/tsenart/vegeta), `jq`, `python3`, images `nginx:1.27` and `traefik:v3.6.25`.

## Run

```sh
./bench.sh images                 # testapp v1, v2, broken (again after changing backend.rs)
./bench.sh run mine s1            # one run: per-second table + summary table
# Run 1 time (default 10) + All scenario + Report
RUNS=1 SYSTEMS="mine nginx traefik-hc" SCENARIOS="s0 s1 s3 s6 s7" ./bench.sh matrix
```

Commit first: every result records the git commit, and `-dirty` is flagged in the manifest.

| System | What a switch does |
|---|---|
| `mine` | `POST /apps/app.localhost/deploy`: pull, start green, wait Ready, swap the Route, drain blue, remove it |
| `mine-fixed`, `mine-none` | the same, but blue is removed after a fixed 3 s / right away (`MINIPAAS_DRAIN`): the controls |
| `nginx` | start the new version, wait until it answers, point the upstream at it, `nginx -s reload` |
| `traefik` | start the new version with the router labels (Docker provider), wait until Traefik serves it, `docker stop` the old one |
| `traefik-hc` | the same, plus Traefik's own health check (`GET /` every 200 ms) and retry middleware (3 attempts): Traefik set up the way it is meant to be run, the main comparison |

`traefik` and `traefik-hc` differ only in labels on the app containers. In both, Traefik adds a new container to the load balancer as soon as it starts; the health check only takes it out again when it fails.

| Scenario | Load | Switches |
|---|---|---|
| `s0` | 60 s | none: overhead of the proxy itself |
| `s1` | 60 s | v1 → v2 at second 20 |
| `s3` | 60 s | as `s1`, long requests last 35 s (more than the 30 s drain limit) |
| `s6` | 60 s | a broken release (answers 500) at second 20: v1 must keep serving |
| `s7` | 300 s | v1 ↔ v2 every 10 s (29 switches) |

1 request in 200 is `/?delay=5000` so long requests are always in flight.

Each system under test gets CPU #2 and 2 GB, the test apps CPUs #4–#7, vegeta CPUs #8–#15 (`taskset`, systemd scope,
`docker --cpuset-cpus`).

Memory: RSS of every process in the system's cgroup (minipaas' scope, the Nginx / Traefik container), before the load
(`idle_rss_mb`) and the highest value during it, sampled every second (`peak_rss_mb`). App containers and the Docker
daemon are not counted. See `bench/spec.md` section 8.

## Recovery time

`bench/recover.py [RUNS]` measures how long an App stays unreachable when `minipaas` restarts: from the process start to the first `200`, with its container still running (`crash`) or stopped as after a host reboot (`reboot`). It writes `bench/results/<date_time>_recover/`. It refuses to start while `bench.sh` runs or when `minipaas` containers exist on the machine.

## Results

- `bench/report.py` reads `/tmp/bench`
- `--save` writes `bench/results/<date_time>/` (`result.md`, `manifest.md`,
`summary.csv`, per-second CSVs, raw data). Columns are explained at the top of `bench/report.py`.
