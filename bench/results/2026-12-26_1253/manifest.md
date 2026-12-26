# Bench manifest 2026-12-26_1253

## Software

| item | value |
|---|---|
| git commit | 35f4a36 |
| testapp:v1 | sha256:175e61ed99cfb5b6111f651d26077506d712a73256a66de7eea817ecfca54207 |
| testapp:v2 | sha256:80f7898d437db9c6ea3bef4b741901da178b90439bc9625c4e71956e9ba6292c |
| testapp:broken | sha256:a06878eac97b54144038b2850e20ce96741e1d9db430422dd81d93128b3e4520 |
| vegeta | Version: v12.12.0 |
| CPU pinning | sut=2 (2G) app=4-7 load=8-15 |
| long requests | 1 in 200, 35000 ms (s3: 35000 ms) |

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
| Size, MB (image includes its base OS) | minipaas binary 10.4, nginx:1.27 image 280, traefik:v3.6.25 image 252 |

## Runs (in the order they ran)

| system | scenario | run | rate | duration | switches | vegeta CPU | commit | command |
|---|---|---|---|---|---|---|---|---|
| mine | s3 | 1 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 1 |
| nginx | s3 | 1 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 1 |
| traefik-hc | s3 | 1 | 500 | 60s | 1 | 5% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 1 |
| mine | s3 | 2 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 2 |
| nginx | s3 | 2 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 2 |
| traefik-hc | s3 | 2 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 2 |
| mine | s3 | 3 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 3 |
| nginx | s3 | 3 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 3 |
| traefik-hc | s3 | 3 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 3 |
| mine | s3 | 4 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 4 |
| nginx | s3 | 4 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 4 |
| traefik-hc | s3 | 4 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 4 |
| mine | s3 | 5 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 5 |
| nginx | s3 | 5 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 5 |
| traefik-hc | s3 | 5 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 5 |
| mine | s3 | 6 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 6 |
| nginx | s3 | 6 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 6 |
| traefik-hc | s3 | 6 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 6 |
| mine | s3 | 7 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 7 |
| nginx | s3 | 7 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 7 |
| traefik-hc | s3 | 7 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 7 |
| mine | s3 | 8 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 8 |
| nginx | s3 | 8 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 8 |
| traefik-hc | s3 | 8 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 8 |
| mine | s3 | 9 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 9 |
| nginx | s3 | 9 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 9 |
| traefik-hc | s3 | 9 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 9 |
| mine | s3 | 10 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s3 10 |
| nginx | s3 | 10 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run nginx s3 10 |
| traefik-hc | s3 | 10 | 500 | 60s | 1 | 4% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run traefik-hc s3 10 |

Raw vegeta results and per-run manifests: `raw.tar.gz` (not committed).
