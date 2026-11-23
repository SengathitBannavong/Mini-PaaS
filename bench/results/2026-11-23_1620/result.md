# Bench result 2026-11-23_1620

Scenarios and systems: `bench/spec.md`, `bench/bench.sh`. Columns: `bench/report.py`.

## Per system and scenario (median / min / max)

| system | scenario | runs | stat | failed | peak_p99_ms | route_eff_ms |
|---|---|---|---|---|---|---|
| mine | s0 | 1 | median | 0 | 202.2 |  |
| mine | s0 | 1 | min | 0 | 202.2 |  |
| mine | s0 | 1 | max | 0 | 202.2 |  |
| nginx | s0 | 1 | median | 0 | 202 |  |
| nginx | s0 | 1 | min | 0 | 202 |  |
| nginx | s0 | 1 | max | 0 | 202 |  |
| traefik | s0 | 1 | median | 0 | 202 |  |
| traefik | s0 | 1 | min | 0 | 202 |  |
| traefik | s0 | 1 | max | 0 | 202 |  |
| traefik-hc | s0 | 1 | median | 0 | 202 |  |
| traefik-hc | s0 | 1 | min | 0 | 202 |  |
| traefik-hc | s0 | 1 | max | 0 | 202 |  |
| mine | s1 | 1 | median | 0 | 201.9 | 578.3 |
| mine | s1 | 1 | min | 0 | 201.9 | 578.3 |
| mine | s1 | 1 | max | 0 | 201.9 | 578.3 |
| nginx | s1 | 1 | median | 0 | 201.9 | 714.9 |
| nginx | s1 | 1 | min | 0 | 201.9 | 714.9 |
| nginx | s1 | 1 | max | 0 | 201.9 | 714.9 |
| traefik | s1 | 1 | median | 1243 | 30012.3 | 490.3 |
| traefik | s1 | 1 | min | 1243 | 30012.3 | 490.3 |
| traefik | s1 | 1 | max | 1243 | 30012.3 | 490.3 |
| traefik-hc | s1 | 1 | median | 0 | 214.3 | 418.1 |
| traefik-hc | s1 | 1 | min | 0 | 214.3 | 418.1 |
| traefik-hc | s1 | 1 | max | 0 | 214.3 | 418.1 |
| mine | s3 | 1 | median | 13 | 201.9 | 559.2 |
| mine | s3 | 1 | min | 13 | 201.9 | 559.2 |
| mine | s3 | 1 | max | 13 | 201.9 | 559.2 |
| nginx | s3 | 1 | median | 0 | 202 | 671.9 |
| nginx | s3 | 1 | min | 0 | 202 | 671.9 |
| nginx | s3 | 1 | max | 0 | 202 | 671.9 |
| traefik | s3 | 1 | median | 2617 | 30018.4 | 417.5 |
| traefik | s3 | 1 | min | 2617 | 30018.4 | 417.5 |
| traefik | s3 | 1 | max | 2617 | 30018.4 | 417.5 |
| traefik-hc | s3 | 1 | median | 52 | 218.4 | 683.1 |
| traefik-hc | s3 | 1 | min | 52 | 218.4 | 683.1 |
| traefik-hc | s3 | 1 | max | 52 | 218.4 | 683.1 |
| mine | s6 | 1 | median | 0 | 201.9 |  |
| mine | s6 | 1 | min | 0 | 201.9 |  |
| mine | s6 | 1 | max | 0 | 201.9 |  |
| nginx | s6 | 1 | median | 0 | 201.9 |  |
| nginx | s6 | 1 | min | 0 | 201.9 |  |
| nginx | s6 | 1 | max | 0 | 201.9 |  |
| traefik | s6 | 1 | median | 9912 | 216.8 |  |
| traefik | s6 | 1 | min | 9912 | 216.8 |  |
| traefik | s6 | 1 | max | 9912 | 216.8 |  |
| traefik-hc | s6 | 1 | median | 123 | 206.6 |  |
| traefik-hc | s6 | 1 | min | 123 | 206.6 |  |
| traefik-hc | s6 | 1 | max | 123 | 206.6 |  |

## Per run

| system | scenario | run | rate | rate_real | requests | failed | p99_ms | peak_p99_ms | switches | route_eff_ms | steps_ms |
|---|---|---|---|---|---|---|---|---|---|---|---|
| mine | s0 | 1 | 500 | 500 | 30000 | 0 | 201.5 | 202.2 | 0/0 |  |  |
| nginx | s0 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 202.0 | 0/0 |  |  |
| traefik | s0 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 202.0 | 0/0 |  |  |
| traefik-hc | s0 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 202.0 | 0/0 |  |  |
| mine | s1 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 201.9 | 1/1 | 578.3 | 79/240/140/4951 |
| nginx | s1 | 1 | 500 | 500 | 30000 | 0 | 201.2 | 201.9 | 1/1 | 714.9 |  |
| traefik | s1 | 1 | 500 | 500 | 30000 | 1243 | 201.5 | 30012.3 | 1/1 | 490.3 |  |
| traefik-hc | s1 | 1 | 500 | 500 | 30000 | 0 | 201.4 | 214.3 | 1/1 | 418.1 |  |
| mine | s3 | 1 | 500 | 500 | 30000 | 13 | 201.3 | 201.9 | 1/1 | 559.2 | 80/237/112/30014 |
| nginx | s3 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 202.0 | 1/1 | 671.9 |  |
| traefik | s3 | 1 | 500 | 500 | 30000 | 2617 | 201.6 | 30018.4 | 1/1 | 417.5 |  |
| traefik-hc | s3 | 1 | 500 | 500 | 30000 | 52 | 201.4 | 218.4 | 1/1 | 683.1 |  |
| mine | s6 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 201.9 | 0/1 |  |  |
| nginx | s6 | 1 | 500 | 500 | 30000 | 0 | 201.3 | 201.9 | 0/1 |  |  |
| traefik | s6 | 1 | 500 | 500 | 30000 | 9912 | 201.4 | 216.8 | 0/1 |  |  |
| traefik-hc | s6 | 1 | 500 | 500 | 30000 | 123 | 201.3 | 206.6 | 0/1 |  |  |

Per-second tables: `seconds/<system>-<scenario>-<run>.csv`.
