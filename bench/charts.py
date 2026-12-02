#!/usr/bin/env python3
"""Charts for the report from one saved result: bench/charts.py bench/results/<date_time>
Writes <dir>/charts/failed.{pdf,png} and route_effective.{pdf,png}. Labels are in Vietnamese (report language).
Reads only summary.csv (per-run rows), so it works without the raw data."""
import csv, os, statistics, sys
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import MaxNLocator

SYSTEMS = ["mine", "nginx", "traefik-hc"]
NAMES = {"mine": "Mini PaaS", "nginx": "Nginx", "traefik-hc": "Traefik"}
COLORS = {"mine": "#257de0", "nginx": "#f47230", "traefik-hc": "#00b894"}  # validated, fixed per system
SCEN = {"s1": "S1 · chuyển 1 lần", "s6": "S6 · bản lỗi (500)", "s7": "S7 · chuyển 29 lần"}
INK, MUTED, GRID = "#191919", "#666666", "#e5e5e5"

d = sys.argv[1]
text = open(os.path.join(d, "summary.csv")).read().split("\n\n")[0]  # first block: one row per run
rows = list(csv.DictReader(text.splitlines()))
def vals(system, scenario, key):
    return [float(r[key]) for r in rows if r["system"] == system and r["scenario"] == scenario and r[key] not in ("", "never")]

plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 9, "axes.edgecolor": MUTED, "axes.labelcolor": INK,
                     "xtick.color": MUTED, "ytick.color": MUTED, "text.color": INK, "axes.spines.top": False,
                     "axes.spines.right": False})
out = os.path.join(d, "charts")
os.makedirs(out, exist_ok=True)

def save(fig, name):
    fig.tight_layout()
    for ext in ("pdf", "png"):
        fig.savefig(os.path.join(out, f"{name}.{ext}"), dpi=200, bbox_inches="tight")
    plt.close(fig)

# 1. failed requests per run: bar = median, whisker = min..max, value written on top (identity is on the x axis)
fig, axes = plt.subplots(1, 3, figsize=(7.2, 2.6))
for ax, sc in zip(axes, ["s1", "s6", "s7"]):
    meds, lo, hi = [], [], []
    for s in SYSTEMS:
        v = vals(s, sc, "failed")
        meds.append(statistics.median(v)); lo.append(min(v)); hi.append(max(v))
    x = range(len(SYSTEMS))
    ax.bar(x, meds, width=0.6, color=[COLORS[s] for s in SYSTEMS], zorder=2)
    ax.errorbar(x, meds, yerr=[[m - l for m, l in zip(meds, lo)], [h - m for m, h in zip(meds, hi)]],
                fmt="none", ecolor=INK, elinewidth=1, capsize=3, zorder=3)
    top = max(hi) or 1
    for i, (m, h) in enumerate(zip(meds, hi)):
        ax.text(i, h + top * 0.04, f"{m:g}", ha="center", va="bottom", fontsize=8)
    ax.set_ylim(0, top * 1.25)
    ax.yaxis.set_major_locator(MaxNLocator(integer=True))
    ax.set_xticks(list(x), [NAMES[s] for s in SYSTEMS], fontsize=8)
    ax.set_title(SCEN[sc], fontsize=9)
    ax.grid(axis="y", color=GRID, zorder=0)
axes[0].set_ylabel("Request lỗi mỗi lần đo")
fig.text(0.5, -0.02, "Cột: trung vị của 10 lần đo · vạch: nhỏ nhất – lớn nhất · 500 req/s", ha="center", fontsize=7.5, color=MUTED)
save(fig, "failed")

# 2. route-effective time: one dot per run (median over that run's switches), line = median of the 10 runs
fig, axes = plt.subplots(1, 2, figsize=(7.2, 2.8), sharey=True)
for ax, sc in zip(axes, ["s1", "s7"]):
    for i, s in enumerate(SYSTEMS):
        v = sorted(vals(s, sc, "route_eff_ms"))
        jitter = [i + (k - (len(v) - 1) / 2) * 0.035 for k in range(len(v))]
        ax.scatter(jitter, v, s=22, color=COLORS[s], edgecolor="white", linewidth=0.8, zorder=3)
        m = statistics.median(v)
        ax.hlines(m, i - 0.28, i + 0.28, color=INK, linewidth=1.5, zorder=4)
        ax.text(i + 0.32, m, f"{m:.0f}", va="center", fontsize=8)
    ax.set_xticks(range(len(SYSTEMS)), [NAMES[s] for s in SYSTEMS], fontsize=8)
    ax.set_xlim(-0.5, len(SYSTEMS) - 0.3)
    ax.set_title(SCEN[sc], fontsize=9)
    ax.grid(axis="y", color=GRID, zorder=0)
axes[0].set_ylabel("Route có hiệu lực (ms)")
axes[0].set_ylim(0, None)
fig.text(0.5, -0.02, "Mỗi chấm: 1 lần đo (trung vị các lần chuyển trong lần đo đó) · vạch ngang: trung vị 10 lần đo",
         ha="center", fontsize=7.5, color=MUTED)
save(fig, "route_effective")
print(f"charts in {out}")
