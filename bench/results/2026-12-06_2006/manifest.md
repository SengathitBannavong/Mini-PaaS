# Bench manifest 2026-12-06_2006

## Software

| item | value |
|---|---|
| git commit | 4302664 |
| testapp:v1 | sha256:175e61ed99cfb5b6111f651d26077506d712a73256a66de7eea817ecfca54207 |
| testapp:v2 | sha256:80f7898d437db9c6ea3bef4b741901da178b90439bc9625c4e71956e9ba6292c |
| testapp:broken | sha256:a06878eac97b54144038b2850e20ce96741e1d9db430422dd81d93128b3e4520 |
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
| Size, MB (image includes its base OS) | minipaas binary 9.8, nginx:1.27 image 280, traefik:v3.6.25 image 252 |

## Runs (in the order they ran)

| system | scenario | run | rate | duration | switches | vegeta CPU | commit | command |
|---|---|---|---|---|---|---|---|---|
| mine | s0 | 1 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run mine s0 1 |
| nginx | s0 | 1 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run nginx s0 1 |
| traefik | s0 | 1 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run traefik s0 1 |
| mine | s7 | 1 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run mine s7 1 |
| nginx | s7 | 1 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 1 |
| traefik | s7 | 1 | 500 | 300s | 29 | 6% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run traefik s7 1 |
| mine | s0 | 2 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run mine s0 2 |
| nginx | s0 | 2 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run nginx s0 2 |
| traefik | s0 | 2 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run traefik s0 2 |
| mine | s7 | 2 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run mine s7 2 |
| nginx | s7 | 2 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 2 |
| traefik | s7 | 2 | 500 | 300s | 29 | 6% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run traefik s7 2 |
| mine | s0 | 3 | 500 | 60s | 0 | 13% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run mine s0 3 |
| nginx | s0 | 3 | 500 | 60s | 0 | 14% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run nginx s0 3 |
| traefik | s0 | 3 | 500 | 60s | 0 | 7% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run traefik s0 3 |
| mine | s7 | 3 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run mine s7 3 |
| nginx | s7 | 3 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run nginx s7 3 |
| traefik | s7 | 3 | 500 | 300s | 29 | 6% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run traefik s7 3 |
| traefik-hc | s0 | 1 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s0 1 |
| traefik-hc | s7 | 1 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 1 |
| traefik-hc | s0 | 2 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s0 2 |
| traefik-hc | s7 | 2 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 2 |
| traefik-hc | s0 | 3 | 500 | 60s | 0 | 6% | 4302664 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s0 3 |
| traefik-hc | s7 | 3 | 500 | 300s | 29 | 7% | 4302664 | RATE=500 DURATION=300s bench/bench.sh run traefik-hc s7 3 |

Raw vegeta results and per-run manifests: `raw.tar.gz` (not committed).
