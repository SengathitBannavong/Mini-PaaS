#!/usr/bin/env python3
"""Summarise bench runs in /tmp/bench (written by bench.sh).
Usage: bench/report.py                     CSV: one line per run, then median/min/max per system+scenario
       bench/report.py --seconds FILE.bin  per-second table and summary table for one run
       bench/report.py --save              write bench/results/<date_time>/ (see save())

failed        5xx or broken connection (code 0)
rate_real     requests per second vegeta really sent; below `rate` = vegeta was the bottleneck
switches      switches that went through / switches asked for (s6: the broken release must be refused)
route_eff_ms  switch command -> first response from the new version, median over the run's switches
              (includes the test app's 100-200 ms delay)
steps_ms      minipaas only: pull/start/ready/drain of the switch Deployments, median per step
idle_rss_mb   RSS of the system under test before the load starts (all processes of its cgroup)
peak_rss_mb   highest RSS during the load, sampled every second (bench/spec.md section 8)
"""
import base64, csv, glob, io, json, os, platform, statistics, subprocess, sys, tarfile, time
from collections import defaultdict

RESULTS = "/tmp/bench"
SAVE_ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "results")
BINARY = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../minipaas/target/release/minipaas")
VERSIONS = ["v1", "v2", "broken"]
FIELDS = ["system", "scenario", "run", "rate", "rate_real", "requests", "failed", "p99_ms",
          "peak_p99_ms", "switches", "route_eff_ms", "steps_ms", "idle_rss_mb", "peak_rss_mb"]
AGG_FIELDS = ["system", "scenario", "runs", "stat", "failed", "peak_p99_ms", "route_eff_ms", "peak_rss_mb"]
SECOND_FIELDS = ["sec", "requests", "failed", "p99_ms"] + VERSIONS
STEPS = ["pull_ms", "start_ms", "ready_ms", "drain_ms"]


def load(bin_path):
    meta = json.load(open(bin_path[:-4] + ".json"))
    with open(bin_path, "rb") as f:
        out = subprocess.run(["vegeta", "encode", "--to", "csv"], stdin=f,
                             capture_output=True, check=True).stdout.decode()
    # timestamp, code, latency, bytes out, bytes in, error, body (base64), ...
    rows = [(int(ts), int(code), int(lat), base64.b64decode(body).decode().strip())
            for ts, code, lat, _o, _i, _e, body, *_ in csv.reader(out.splitlines())]
    return meta, rows


def is_failed(code):
    return code == 0 or code >= 500


def p99(lats_ns):
    lats = sorted(lats_ns)
    return lats[min(len(lats) - 1, int(len(lats) * 0.99))] / 1e6


def per_second(rows):
    t0 = min(r[0] for r in rows)
    sec = defaultdict(list)
    for r in rows:
        sec[(r[0] - t0) // 10**9].append(r)
    return dict(sorted(sec.items()))


def seconds_table(rows):
    table = []
    for s, reqs in per_second(rows).items():
        bodies = [r[3] for r in reqs]
        table.append([s, len(reqs), sum(is_failed(r[1]) for r in reqs),
                      f"{p99([r[2] for r in reqs]):.1f}"] + [bodies.count(v) for v in VERSIONS])
    return table


def route_effective(sw, rows):
    """ms from the switch command to the first response of the new version (sent after it)"""
    done = [ts + lat for ts, _, lat, body in rows if body == sw["to"] and ts >= sw["at_ns"]]
    return (min(done) - sw["at_ns"]) / 1e6 if done else None


def summary(meta, rows):
    switches = meta["switches"]
    ok = [s for s in switches if s["ok"]]
    eff = [e for e in (route_effective(s, rows) for s in ok) if e is not None]
    infos = [s["info"] for s in ok if isinstance(s["info"], dict)]
    steps = "/".join(str(round(statistics.median(i[k] for i in infos))) for k in STEPS) if infos else ""
    rss = meta.get("rss_mb", {})  # older runs have none
    span = (max(r[0] for r in rows) - min(r[0] for r in rows)) / 1e9
    return [meta["system"], meta["scenario"], meta["run"], meta["rate"],
            f"{(len(rows) - 1) / span:.0f}" if span else "",
            len(rows), sum(is_failed(r[1]) for r in rows),
            f"{p99([r[2] for r in rows]):.1f}",
            f"{max(p99([r[2] for r in s]) for s in per_second(rows).values()):.1f}",
            f"{len(ok)}/{len(switches)}",
            f"{statistics.median(eff):.1f}" if eff else ("never" if ok else ""),
            steps, rss.get("idle", ""), rss.get("peak", "")]


def aggregate(summaries):
    groups = defaultdict(list)
    for s in summaries:
        d = dict(zip(FIELDS, s))
        groups[(d["system"], d["scenario"])].append(d)
    table = []
    for (system, scenario), ds in groups.items():
        for name, fn in [("median", statistics.median), ("min", min), ("max", max)]:
            row = [system, scenario, len(ds), name]
            for k in AGG_FIELDS[4:]:
                vals = [float(d[k]) for d in ds if d[k] not in ("", "never")]
                row.append(f"{fn(vals):g}" if vals else "")
            table.append(row)
    return table


def to_csv(header, table):
    buf = io.StringIO()
    w = csv.writer(buf, lineterminator="\n")
    w.writerow(header)
    w.writerows(table)
    return buf.getvalue()


def to_table(header, table):
    """Aligned columns for the terminal"""
    rows = [[str(c) for c in header]] + [[str(c) for c in r] for r in table]
    widths = [max(len(r[i]) for r in rows) for i in range(len(header))]
    return "\n".join("  ".join(c.ljust(w) for c, w in zip(r, widths)).rstrip() for r in rows) + "\n"


def to_md(header, table):
    lines = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    lines += ["| " + " | ".join(str(c) for c in row) + " |" for row in table]
    return "\n".join(lines) + "\n"


def sh(*cmd):
    try:
        return subprocess.run(cmd, capture_output=True, text=True).stdout.strip()
    except OSError:
        return ""


def machine():
    cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "")
    mem_kb = int(next(l.split()[1] for l in open("/proc/meminfo") if l.startswith("MemTotal")))
    image = lambda name: sh("docker", "image", "inspect", "-f", "{{.Id}}", name)
    return [
        ("OS", sh("cat", "/etc/fedora-release") or platform.platform()),
        ("Kernel", platform.release()),
        ("CPU", f"{cpu} ({os.cpu_count()} threads)"),
        ("RAM", f"{mem_kb / 1024**2:.1f} GiB"),
        ("CPU power (EPP / governor)",
         sh("cat", "/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference") + " / " +
         sh("cat", "/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")),
        ("Docker", sh("docker", "version", "--format", "{{.Server.Version}}")),
        ("nginx:1.27 image", image("nginx:1.27")),
        ("traefik:v3.6.25 image", image("traefik:v3.6.25")),
        ("Size, MB (image includes its base OS)", "minipaas binary {:.1f}, nginx:1.27 image {:.0f}, traefik:v3.6.25 image {:.0f}".format(
            os.path.getsize(BINARY) / 1e6,
            *(int(sh("docker", "image", "inspect", "-f", "{{.Size}}", i) or 0) / 1e6 for i in ["nginx:1.27", "traefik:v3.6.25"]))),
    ]


def save(runs):
    """bench/results/<date_time>/: manifest.md, result.md, summary.csv, seconds/*.csv, raw.tar.gz"""
    out = os.path.join(SAVE_ROOT, time.strftime("%Y-%m-%d_%H%M"))
    os.makedirs(os.path.join(out, "seconds"), exist_ok=False)
    summaries = []
    for bin_path, meta, rows in runs:
        summaries.append(summary(meta, rows))
        name = os.path.basename(bin_path)[:-4] + ".csv"
        open(os.path.join(out, "seconds", name), "w").write(to_csv(SECOND_FIELDS, seconds_table(rows)))
    agg = aggregate(summaries)

    open(os.path.join(out, "summary.csv"), "w").write(
        to_csv(FIELDS, summaries) + "\n" + to_csv(AGG_FIELDS, agg))
    open(os.path.join(out, "result.md"), "w").write(
        f"# Bench result {os.path.basename(out)}\n\n"
        "Scenarios and systems: `bench/spec.md`, `bench/bench.sh`. Columns: `bench/report.py`.\n\n"
        "## Per system and scenario (median / min / max)\n\n" + to_md(AGG_FIELDS, agg) +
        "\n## Per run\n\n" + to_md(FIELDS, summaries) +
        "\nPer-second tables: `seconds/<system>-<scenario>-<run>.csv`.\n")

    metas = [m for _, m, _ in runs]
    commits = sorted({m["git_commit"] for m in metas})
    warn = []
    if len(commits) > 1:
        warn.append(f"runs come from different commits: {', '.join(commits)}")
    if any(c.endswith("-dirty") for c in commits):
        warn.append("some runs had uncommitted changes (-dirty)")
    slow = [f"{s[0]} {s[1]} {s[2]}" for s in summaries if s[4] and float(s[4]) < 0.99 * s[3]]
    if slow:
        warn.append(f"vegeta sent less than the asked rate in: {', '.join(slow)}")
    first = metas[0]
    run_table = [[m["system"], m["scenario"], m["run"], m["rate"], m["duration"], len(m["switches"]),
                  m["vegeta_cpu"], m["git_commit"],
                  f"RATE={m['rate']} DURATION={m['duration']} bench/bench.sh run {m['system']} "
                  f"{m['scenario']} {m['run']}"]
                 for m in metas]
    open(os.path.join(out, "manifest.md"), "w").write(
        f"# Bench manifest {os.path.basename(out)}\n\n" +
        "".join(f"> **Warning:** {w}\n>\n" for w in warn) + ("\n" if warn else "") +
        "## Software\n\n" + to_md(["item", "value"], [
            ["git commit", ", ".join(commits)],
            *[[f"testapp:{v}", first["testapp"][v]] for v in VERSIONS],
            ["vegeta", first["vegeta"]],
            ["CPU pinning", first["pin"]],
            ["long requests", first["slow"] + " (s3: 35000 ms)"],
        ]) +
        "\n## Machine (captured when saving)\n\n" + to_md(["item", "value"], machine()) +
        "\n## Runs (in the order they ran)\n\n" +
        to_md(["system", "scenario", "run", "rate", "duration", "switches", "vegeta CPU", "commit",
               "command"], run_table) +
        "\nRaw vegeta results and per-run manifests: `raw.tar.gz` (not committed).\n")

    with tarfile.open(os.path.join(out, "raw.tar.gz"), "w:gz") as tar:
        for bin_path, _, _ in runs:
            tar.add(bin_path, arcname=os.path.basename(bin_path))
            tar.add(bin_path[:-4] + ".json", arcname=os.path.basename(bin_path)[:-4] + ".json")
    return out


if sys.argv[1:2] == ["--seconds"]:
    meta, rows = load(sys.argv[2])
    print(to_table(SECOND_FIELDS, seconds_table(rows)))
    print(to_table(FIELDS, [summary(meta, rows)]), end="")
    sys.exit()

paths = []
for p in sorted(glob.glob(f"{RESULTS}/*-*.bin"), key=os.path.getmtime):
    if os.path.exists(p[:-4] + ".json"):
        paths.append(p)
    else:  # an aborted run leaves results without a manifest
        print(f"skipping {p}: no manifest {os.path.basename(p)[:-4]}.json", file=sys.stderr)
if not paths:
    sys.exit(f"no runs in {RESULTS}")
runs = [(p, *load(p)) for p in paths]

if sys.argv[1:2] == ["--save"]:
    print(f"saved to {save(runs)}")
    sys.exit()

summaries = [summary(m, r) for _, m, r in runs]
print(to_table(FIELDS, summaries))
print(to_table(AGG_FIELDS, aggregate(summaries)), end="")
