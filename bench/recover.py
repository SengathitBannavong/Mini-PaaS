#!/usr/bin/env python3
"""Measure how long minipaas needs to serve an App again after it restarts.
Usage: bench/recover.py [RUNS]      (default 10 runs per case; needs ports 3000, 3001 and 5000)

crash    kill -9 minipaas, the App's container keeps running
reboot   kill -9 minipaas and docker stop the container: what a host reboot leaves behind.
         Boot time of the host, Docker and systemd is not included.

recover_ms   minipaas process start -> first 200 through the router, polled every 1 ms
bad          complete responses other than 200 before that (404 no Route, 502/503 App not up)
no_answer    polls that got no response (port not open yet, connection cut)
Each run also checks that the same container and version serve afterwards.
"""
import csv, http.client, json, os, platform, secrets, socket, statistics, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
BINARY = os.path.join(HERE, "../minipaas/target/release/minipaas")
HOST, IMAGE = "recover.localhost", "localhost:5000/testapp:v1"
CPU_SUT, CPU_APP = "2", "4-7"  # same pinning as bench.sh
KEY = secrets.token_hex(32)
POLL_S, LIMIT_S = 0.001, 60
FIELDS = ["case", "run", "recover_ms", "bad", "no_answer"]


def sh(*cmd):
    return subprocess.run(cmd, check=True, capture_output=True, text=True).stdout.strip()


def containers(*args, label=f"minipaas.host={HOST}"):
    return sh("docker", "ps", "-q", "--no-trunc", *args, "--filter", f"label={label}").split()


def get(path="/?delay=0"):
    """(status, body) through the router, or (None, "") without a complete response"""
    conn = http.client.HTTPConnection("127.0.0.1", 3000, timeout=5)
    try:
        conn.request("GET", path, headers={"Host": HOST})
        res = conn.getresponse()
        return res.status, res.read().decode().strip()
    except (OSError, http.client.HTTPException):
        return None, ""
    finally:
        conn.close()


def start(workdir):
    env = dict(os.environ, MINIPAAS_API_KEY=KEY, MINIPAAS_DB=f"{workdir}/mine.db", MINIPAAS_REPLICA_CPUS=CPU_APP)
    with open(f"{workdir}/minipaas.log", "a") as log:
        return subprocess.Popen(["taskset", "-c", CPU_SUT, BINARY], env=env, stdout=log, stderr=log, cwd=workdir)


def wait_200():
    """Poll until the first 200; returns (bad, no_answer)"""
    bad = no_answer = 0
    deadline = time.monotonic() + LIMIT_S
    while time.monotonic() < deadline:
        status, _ = get()
        if status == 200:
            return bad, no_answer
        bad += status is not None
        no_answer += status is None
        time.sleep(POLL_S)
    raise SystemExit(f"no 200 within {LIMIT_S} s")


def deploy():
    conn = http.client.HTTPConnection("127.0.0.1", 3001, timeout=120)
    conn.request("POST", f"/apps/{HOST}/deploy?wait=true", json.dumps({"image": IMAGE}),
                 {"Authorization": f"Bearer {KEY}", "Content-Type": "application/json"})
    res = conn.getresponse()
    if res.status != 200:
        raise SystemExit(f"deploy failed: {res.status} {res.read().decode()}")


def stop(proc):
    proc.kill()
    proc.wait()


def refuse_if_busy():
    """recover() acts on every minipaas container, so never run next to real Apps or bench.sh"""
    if subprocess.run(["pgrep", "-f", r"bench\.sh (matrix|run)"], capture_output=True).returncode == 0:
        raise SystemExit("bench.sh is running: wait for it to finish")
    for port in (3000, 3001):
        with socket.socket() as s:
            if s.connect_ex(("127.0.0.1", port)) == 0:
                raise SystemExit(f"port {port} is in use: stop minipaas first")
    if containers("-a", label="minipaas.host"):
        raise SystemExit("minipaas containers exist on this machine: remove them first")


def push_image():
    sh("docker", "start", "bench-registry")  # created by bench.sh
    time.sleep(1)
    sh("docker", "tag", "testapp:v1", IMAGE)
    sh("docker", "push", "-q", IMAGE)


def measure(case, run, workdir):
    """minipaas is stopped and its container runs; returns (new process, result row)"""
    before = containers()
    if case == "reboot":
        sh("docker", "stop", *before)
        assert not containers(), "container still running"
    t0 = time.monotonic()
    proc = start(workdir)
    try:
        bad, no_answer = wait_200()
        ms = (time.monotonic() - t0) * 1000
        assert containers() == before, "a different container serves"
        assert get() == (200, "v1"), "wrong version"
    except BaseException:
        stop(proc)
        raise
    return proc, dict(zip(FIELDS, [case, run, round(ms, 1), bad, no_answer]))


def run_all(runs, workdir):
    rows = []
    proc = start(workdir)
    try:
        while get()[0] is None:
            if proc.poll() is not None:
                raise SystemExit(open(f"{workdir}/minipaas.log").read())
            time.sleep(0.05)
        deploy()
        for run in range(1, runs + 1):
            for case in ("crash", "reboot"):
                stop(proc)
                proc, row = measure(case, run, workdir)
                rows.append(row)
                print(row, flush=True)
    finally:
        stop(proc)
        left = containers("-a")
        if left:
            sh("docker", "rm", "-f", *left)
    return rows


def save(rows):
    commit = sh("git", "-C", HERE, "rev-parse", "--short", "HEAD")
    if subprocess.run(["git", "-C", HERE, "diff", "--quiet", "HEAD"]).returncode:
        commit += "-dirty"
    out = os.path.join(HERE, "results", time.strftime("%Y-%m-%d_%H%M") + "_recover")
    os.makedirs(out)
    with open(f"{out}/runs.csv", "w", newline="") as f:
        writer = csv.DictWriter(f, FIELDS)
        writer.writeheader()
        writer.writerows(rows)
    lines = ["# Recovery time", "",
             f"Commit `{commit}`, kernel {platform.release()}, 1 App, 1 Replica (`testapp:v1`). "
             "Cases and columns: `bench/recover.py`.", "",
             "| case | runs | recover_ms median | min | max | bad median | bad max |",
             "|---|---|---|---|---|---|---|"]
    for case in ("crash", "reboot"):
        ms = [r["recover_ms"] for r in rows if r["case"] == case]
        bad = [r["bad"] for r in rows if r["case"] == case]
        lines.append(f"| {case} | {len(ms)} | {statistics.median(ms):.1f} | {min(ms)} | {max(ms)} "
                     f"| {statistics.median(bad):g} | {max(bad)} |")
    with open(f"{out}/result.md", "w") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines), f"\nsaved to {out}")


if __name__ == "__main__":
    refuse_if_busy()
    push_image()
    with tempfile.TemporaryDirectory(prefix="bench-recover-") as tmp:
        result = run_all(int(sys.argv[1]) if len(sys.argv) > 1 else 10, tmp)
    save(result)
