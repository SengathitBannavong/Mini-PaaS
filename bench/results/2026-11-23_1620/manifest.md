# Bench manifest 2026-11-23_1620

## Software

| item | value |
|---|---|
| git commit | e716a33 |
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
| Kernel | 7.3.4-100.fc43.x86_64 |
| CPU | AMD Ryzen 7 6800HS with Radeon Graphics (16 threads) |
| RAM | 14.9 GiB |
| CPU power (EPP / governor) | performance / performance |
| Docker | 29.9.3 |
| nginx:1.27 image | sha256:6784fb0834aa7dbbe12e3d7471e69c290df3e6ba810dc38b34ae33d3c1c05f7d |
| traefik:v3.6.25 image | sha256:31267173a15b4944e797a76ffd9c419707c8d8b32fe5b610f80cd0cfa05f372d |

## Runs (in the order they ran)

| system | scenario | run | rate | duration | switches | vegeta CPU | commit | command |
|---|---|---|---|---|---|---|---|---|
| mine | s0 | 1 | 500 | 60s | 0 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run mine s0 1 |
| nginx | s0 | 1 | 500 | 60s | 0 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run nginx s0 1 |
| traefik | s0 | 1 | 500 | 60s | 0 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik s0 1 |
| traefik-hc | s0 | 1 | 500 | 60s | 0 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s0 1 |
| mine | s1 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run mine s1 1 |
| nginx | s1 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run nginx s1 1 |
| traefik | s1 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik s1 1 |
| traefik-hc | s1 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s1 1 |
| mine | s3 | 1 | 500 | 60s | 1 | 4% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run mine s3 1 |
| nginx | s3 | 1 | 500 | 60s | 1 | 4% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 1 |
| traefik | s3 | 1 | 500 | 60s | 1 | 4% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik s3 1 |
| traefik-hc | s3 | 1 | 500 | 60s | 1 | 4% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 1 |
| mine | s6 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run mine s6 1 |
| nginx | s6 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run nginx s6 1 |
| traefik | s6 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik s6 1 |
| traefik-hc | s6 | 1 | 500 | 60s | 1 | 6% | e716a33 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s6 1 |

Raw vegeta results and per-run manifests: `raw.tar.gz` (not committed).
