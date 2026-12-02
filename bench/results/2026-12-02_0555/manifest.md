# Bench manifest 2026-12-02_0555

## Software

| item | value |
|---|---|
| git commit | 5c7a4d4 |
| testapp:v1 | sha256:5ef76186c617514fca1b872e031cb134b89dfc6c97fee057bd2dbf75b49fe817 |
| testapp:v2 | sha256:1209bc80185231b698da456aea9f5e18e6856816a88c2910bdd2b511aa02a1de |
| testapp:broken | sha256:2e46a518d50084bc440d3c2d1b38999d644143f8fb77f93446646a26c55f5048 |
| vegeta | Version: v12.12.0 |
| CPU pinning | sut=2 (2G) app=4-7 load=8-15 |
| long requests | 1 in 200, 5000 ms (s3: 35000 ms) |

## Machine (captured when saving)

| item | value |
|---|---|
| OS | Fedora release 43 (Forty Three) |
| Kernel | 7.3.6-100.fc43.x86_64 |
| CPU | AMD Ryzen 7 6800HS with Radeon Graphics (16 threads) |
| RAM | 14.9 GiB |
| CPU power (EPP / governor) | performance / performance |
| Docker | 29.9.3 |
| nginx:1.27 image | sha256:6784fb0834aa7dbbe12e3d7471e69c290df3e6ba810dc38b34ae33d3c1c05f7d |
| traefik:v3.6.25 image | sha256:31267173a15b4944e797a76ffd9c419707c8d8b32fe5b610f80cd0cfa05f372d |

## Runs (in the order they ran)

| system | scenario | run | rate | duration | switches | vegeta CPU | commit | command |
|---|---|---|---|---|---|---|---|---|
| mine | s1 | 1 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 1 |
| nginx | s1 | 1 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 1 |
| traefik-hc | s1 | 1 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 1 |
| mine | s6 | 1 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 1 |
| nginx | s6 | 1 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 1 |
| traefik-hc | s6 | 1 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 1 |
| mine | s7 | 1 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 1 |
| nginx | s7 | 1 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 1 |
| traefik-hc | s7 | 1 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 1 |
| mine | s1 | 2 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 2 |
| nginx | s1 | 2 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 2 |
| traefik-hc | s1 | 2 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 2 |
| mine | s6 | 2 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 2 |
| nginx | s6 | 2 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 2 |
| traefik-hc | s6 | 2 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 2 |
| mine | s7 | 2 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 2 |
| nginx | s7 | 2 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 2 |
| traefik-hc | s7 | 2 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 2 |
| mine | s1 | 3 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 3 |
| nginx | s1 | 3 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 3 |
| traefik-hc | s1 | 3 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 3 |
| mine | s6 | 3 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 3 |
| nginx | s6 | 3 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 3 |
| traefik-hc | s6 | 3 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 3 |
| mine | s7 | 3 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 3 |
| nginx | s7 | 3 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 3 |
| traefik-hc | s7 | 3 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 3 |
| mine | s1 | 4 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 4 |
| nginx | s1 | 4 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 4 |
| traefik-hc | s1 | 4 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 4 |
| mine | s6 | 4 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 4 |
| nginx | s6 | 4 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 4 |
| traefik-hc | s6 | 4 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 4 |
| mine | s7 | 4 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 4 |
| nginx | s7 | 4 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 4 |
| traefik-hc | s7 | 4 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 4 |
| mine | s1 | 5 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 5 |
| nginx | s1 | 5 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 5 |
| traefik-hc | s1 | 5 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 5 |
| mine | s6 | 5 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 5 |
| nginx | s6 | 5 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 5 |
| traefik-hc | s6 | 5 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 5 |
| mine | s7 | 5 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 5 |
| nginx | s7 | 5 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 5 |
| traefik-hc | s7 | 5 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 5 |
| mine | s1 | 6 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 6 |
| nginx | s1 | 6 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 6 |
| traefik-hc | s1 | 6 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 6 |
| mine | s6 | 6 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 6 |
| nginx | s6 | 6 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 6 |
| traefik-hc | s6 | 6 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 6 |
| mine | s7 | 6 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 6 |
| nginx | s7 | 6 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 6 |
| traefik-hc | s7 | 6 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 6 |
| mine | s1 | 7 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 7 |
| nginx | s1 | 7 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 7 |
| traefik-hc | s1 | 7 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 7 |
| mine | s6 | 7 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 7 |
| nginx | s6 | 7 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 7 |
| traefik-hc | s6 | 7 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 7 |
| mine | s7 | 7 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 7 |
| nginx | s7 | 7 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 7 |
| traefik-hc | s7 | 7 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 7 |
| mine | s1 | 8 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 8 |
| nginx | s1 | 8 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 8 |
| traefik-hc | s1 | 8 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 8 |
| mine | s6 | 8 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 8 |
| nginx | s6 | 8 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 8 |
| traefik-hc | s6 | 8 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 8 |
| mine | s7 | 8 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 8 |
| nginx | s7 | 8 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 8 |
| traefik-hc | s7 | 8 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 8 |
| mine | s1 | 9 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 9 |
| nginx | s1 | 9 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 9 |
| traefik-hc | s1 | 9 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 9 |
| mine | s6 | 9 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 9 |
| nginx | s6 | 9 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 9 |
| traefik-hc | s6 | 9 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 9 |
| mine | s7 | 9 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 9 |
| nginx | s7 | 9 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 9 |
| traefik-hc | s7 | 9 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 9 |
| mine | s1 | 10 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s1 10 |
| nginx | s1 | 10 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 10 |
| traefik-hc | s1 | 10 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 10 |
| mine | s6 | 10 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run mine s6 10 |
| nginx | s6 | 10 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 10 |
| traefik-hc | s6 | 10 | 500 | 60s | 1 | 6% | 5c7a4d4 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 10 |
| mine | s7 | 10 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run mine s7 10 |
| nginx | s7 | 10 | 500 | 300s | 29 | 7% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 10 |
| traefik-hc | s7 | 10 | 500 | 300s | 29 | 6% | 5c7a4d4 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 10 |

Raw vegeta results and per-run manifests: `raw.tar.gz` (not committed).
