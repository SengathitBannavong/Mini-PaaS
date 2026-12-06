# Bench result 2026-12-06_1708

Scenarios and systems: `bench/spec.md`, `bench/bench.sh`. Columns: `bench/report.py`.

## Per system and scenario (median / min / max)

| system | scenario | runs | stat | failed | peak_p99_ms | route_eff_ms |
|---|---|---|---|---|---|---|
| mine | s1 | 3 | median | 0 | 202.1 | 670.3 |
| mine | s1 | 3 | min | 0 | 202 | 617.4 |
| mine | s1 | 3 | max | 0 | 202.1 | 925.6 |
| mine-fixed | s1 | 3 | median | 5 | 201.9 | 680.3 |
| mine-fixed | s1 | 3 | min | 5 | 201.9 | 593.5 |
| mine-fixed | s1 | 3 | max | 5 | 202.2 | 722.3 |
| mine-none | s1 | 3 | median | 88 | 202.2 | 742.9 |
| mine-none | s1 | 3 | min | 83 | 201.9 | 588.6 |
| mine-none | s1 | 3 | max | 88 | 255.1 | 766.1 |

## Per run

| system | scenario | run | rate | rate_real | requests | failed | p99_ms | peak_p99_ms | switches | route_eff_ms | steps_ms |
|---|---|---|---|---|---|---|---|---|---|---|---|
| mine | s1 | 1 | 500 | 500 | 30000 | 0 | 201.2 | 202.0 | 1/1 | 925.6 | 79/484/218/5005 |
| mine-fixed | s1 | 1 | 500 | 500 | 30000 | 5 | 201.3 | 201.9 | 1/1 | 722.3 | 76/273/242/3001 |
| mine-none | s1 | 1 | 500 | 500 | 30000 | 83 | 201.3 | 201.9 | 1/1 | 766.1 | 81/277/282/0 |
| mine | s1 | 2 | 500 | 500 | 30000 | 0 | 201.3 | 202.1 | 1/1 | 670.3 | 74/297/184/4847 |
| mine-fixed | s1 | 2 | 500 | 500 | 30000 | 5 | 201.4 | 201.9 | 1/1 | 680.3 | 75/266/212/3001 |
| mine-none | s1 | 2 | 500 | 500 | 30000 | 88 | 201.4 | 255.1 | 1/1 | 742.9 | 74/295/253/0 |
| mine | s1 | 3 | 500 | 500 | 30000 | 0 | 201.4 | 202.1 | 1/1 | 617.4 | 75/262/152/4900 |
| mine-fixed | s1 | 3 | 500 | 500 | 30000 | 5 | 201.2 | 202.2 | 1/1 | 593.5 | 76/241/147/3000 |
| mine-none | s1 | 3 | 500 | 500 | 30000 | 88 | 201.3 | 202.2 | 1/1 | 588.6 | 74/246/124/0 |

Per-second tables: `seconds/<system>-<scenario>-<run>.csv`.
