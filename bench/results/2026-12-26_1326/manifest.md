# Bench manifest 2026-12-26_1326

## Software

| item | value |
|---|---|
| git commit | 35f4a36 |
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
| Size, MB (image includes its base OS) | minipaas binary 10.4, nginx:1.27 image 280, traefik:v3.6.25 image 252 |

## Runs (in the order they ran)

| system | scenario | run | rate | duration | switches | vegeta CPU | commit | command |
|---|---|---|---|---|---|---|---|---|
| mine | s1 | 1 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 1 |
| mine-fixed | s1 | 1 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 1 |
| mine-none | s1 | 1 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 1 |
| mine | s1 | 2 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 2 |
| mine-fixed | s1 | 2 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 2 |
| mine-none | s1 | 2 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 2 |
| mine | s1 | 3 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 3 |
| mine-fixed | s1 | 3 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 3 |
| mine-none | s1 | 3 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 3 |
| mine | s1 | 4 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 4 |
| mine-fixed | s1 | 4 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 4 |
| mine-none | s1 | 4 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 4 |
| mine | s1 | 5 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 5 |
| mine-fixed | s1 | 5 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 5 |
| mine-none | s1 | 5 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 5 |
| mine | s1 | 6 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 6 |
| mine-fixed | s1 | 6 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 6 |
| mine-none | s1 | 6 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 6 |
| mine | s1 | 7 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 7 |
| mine-fixed | s1 | 7 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 7 |
| mine-none | s1 | 7 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 7 |
| mine | s1 | 8 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 8 |
| mine-fixed | s1 | 8 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 8 |
| mine-none | s1 | 8 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 8 |
| mine | s1 | 9 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 9 |
| mine-fixed | s1 | 9 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 9 |
| mine-none | s1 | 9 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 9 |
| mine | s1 | 10 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine s1 10 |
| mine-fixed | s1 | 10 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-fixed s1 10 |
| mine-none | s1 | 10 | 500 | 60s | 1 | 6% | 35f4a36 | RATE=500 DURATION=60s bench/bench.sh run mine-none s1 10 |

Raw vegeta results and per-run manifests: `raw.tar.gz` (not committed).
