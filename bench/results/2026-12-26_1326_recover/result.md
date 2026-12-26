# Recovery time

Commit `35f4a36`, kernel 7.3.6-100.fc43.x86_64, 1 App, 1 Replica (`testapp:v1`). Cases and columns: `bench/recover.py`.

| case | runs | recover_ms median | min | max | bad median | bad max |
|---|---|---|---|---|---|---|
| crash | 10 | 9.9 | 9.2 | 11.0 | 0 | 0 |
| reboot | 10 | 131.4 | 120.9 | 137.3 | 0 | 1 |
