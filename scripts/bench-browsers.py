"""Compare fis with the other installed browsers: memory, idle CPU and launch time.

Usage: python3 scripts/bench-browsers.py <out.jsonl> <scratch dir> <winwait binary> <fis session.sqlite3> <rounds>

Per round and per browser: load the eight sites from scripts/weigh.py, wait 60 s,
sum `footprint` over the browser and its helpers, then measure CPU time over 30 s.
Then launch time: start with about:blank and poll CoreGraphics for the first window.
Chrome, Brave and Edge run the binary with a fresh temporary profile and are measured by
process tree; fis uses scripts/weigh.py's session handling; Safari opens a new window
in the user's Safari and closes only that window (helpers matched by start time).
One JSON line per measurement is appended to <out.jsonl>.
"""
import json, os, re, shutil, signal, sqlite3, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from weigh import SITES, MODES, helpers, footprint as _fp

OUT, SCRATCH, WINWAIT, DB, ROUNDS = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])
FIS = "/Applications/fis.app/Contents/MacOS/fis"
CHROMIUM = {
    "Google Chrome": "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "Brave Browser": "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    "Microsoft Edge": "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
}
SETTLE, WINDOW = 60, 30


def log(**row):
    row["t"] = time.strftime("%H:%M:%S")
    with open(OUT, "a") as f:
        f.write(json.dumps(row) + "\n")
    print(row, flush=True)


def ps_table():
    out = subprocess.run(["ps", "-Ao", "pid=,ppid=,command="], capture_output=True, text=True).stdout
    rows = []
    for line in out.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3:
            rows.append((int(parts[0]), int(parts[1]), parts[2]))
    return rows


def descendants(root):
    rows = ps_table()
    kids, found, todo = {}, {root}, [root]
    for pid, ppid, _ in rows:
        kids.setdefault(ppid, []).append(pid)
    while todo:
        for k in kids.get(todo.pop(), []):
            if k not in found:
                found.add(k)
                todo.append(k)
    return sorted(found)


def cputime(pids):
    """Cumulative CPU seconds per pid from ps TIME (centisecond resolution)."""
    if not pids:
        return {}
    out = subprocess.run(["ps", "-o", "pid=,time=", "-p", ",".join(map(str, pids))], capture_output=True, text=True).stdout
    res = {}
    for line in out.splitlines():
        pid, t = line.split()
        parts = t.split(":")
        res[int(pid)] = sum(float(p) * m for p, m in zip(reversed(parts), (1, 60, 3600)))
    return res


def idle_cpu(find_pids):
    first = cputime(find_pids())
    t0 = time.time()
    time.sleep(WINDOW)
    last = cputime(find_pids())
    dt = time.time() - t0
    used = sum(v - first.get(p, 0.0) for p, v in last.items())
    return 100 * used / dt


def fp_total(pids):
    total, failed = 0.0, 0
    for p in pids:
        mb = _fp(p)
        if mb == 0.0:
            failed += 1
        total += mb
    return total, failed


def version(path):
    return subprocess.run(["defaults", "read", path + "/Contents/Info", "CFBundleShortVersionString"], capture_output=True, text=True).stdout.strip()


VERSIONS = {
    "fis": version("/Applications/fis.app"),
    "Safari": version("/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app"),
    "Google Chrome": version("/Applications/Google Chrome.app"),
    "Brave Browser": version("/Applications/Brave Browser.app"),
    "Microsoft Edge": version("/Applications/Microsoft Edge.app"),
}


def stop_chromium(proc, tag):
    proc.terminate()
    try:
        proc.wait(timeout=25)
    except subprocess.TimeoutExpired:
        pass
    time.sleep(3)
    for _ in range(3):
        left = subprocess.run(["pgrep", "-f", tag], capture_output=True, text=True).stdout.split()
        if not left:
            return
        for pid in left:
            try:
                os.kill(int(pid), signal.SIGKILL)
            except ProcessLookupError:
                pass
        time.sleep(2)


def chromium_run(name, round_no, urls, measure):
    tag = tempfile.mkdtemp(prefix=f"{name.split()[0].lower()}-", dir=os.path.join(SCRATCH, "bench-profiles"))
    proc = subprocess.Popen([CHROMIUM[name], f"--user-data-dir={tag}", "--no-first-run", "--no-default-browser-check", *urls], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    t0 = time.time()
    try:
        if measure == "launch":
            r = subprocess.run([WINWAIT, str(proc.pid), str(t0), "30"], capture_output=True, text=True).stdout.strip()
            log(browser=name, version=VERSIONS[name], metric="launch_time", run=round_no, value=float(r) if r != "timeout" else None, unit="ms", note="" if r != "timeout" else "no window within 30 s")
            return
        time.sleep(max(0, SETTLE - (time.time() - t0)))
        if proc.poll() is not None:
            log(browser=name, version=VERSIONS[name], metric="memory", run=round_no, value=None, unit="MB", note="launched process exited")
            return
        find = lambda: descendants(proc.pid)
        pids = find()
        assert tag in " ".join(c for p, _, c in ps_table() if p == proc.pid), "main process not tied to temp profile"
        mb, failed = fp_total(pids)
        cmds = {p: c for p, _, c in ps_table() if p in pids}
        renderers = sum(1 for c in cmds.values() if "--type=renderer" in c)
        log(browser=name, version=VERSIONS[name], metric="memory", run=round_no, value=round(mb, 1), unit="MB", processes=len(pids), renderers=renderers, footprint_failed=failed)
        cpu = idle_cpu(find)
        log(browser=name, version=VERSIONS[name], metric="idle_cpu", run=round_no, value=round(cpu, 2), unit="percent of one core")
    finally:
        stop_chromium(proc, tag)
        shutil.rmtree(tag, ignore_errors=True)


def fis_switch():
    db = sqlite3.connect(DB)
    before = dict(db.execute("SELECT key,value FROM settings").fetchall())
    for key, value in MODES["Balanced"].items():
        db.execute("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", (key, value))
    profile = db.execute("SELECT profile FROM tabs ORDER BY id LIMIT 1").fetchone()[0]
    previous = db.execute("SELECT tab FROM selection").fetchone()
    tabs = [db.execute("INSERT INTO tabs(profile,url,rank) VALUES(?,?,9e9)", (profile, u)).lastrowid for u in SITES]
    db.commit()
    db.close()
    return before, previous, tabs


def fis_restore(before, previous, tabs, started):
    db = sqlite3.connect(DB)
    db.executemany("DELETE FROM tabs WHERE id=?", [(t,) for t in tabs])
    db.execute("DELETE FROM settings")
    db.executemany("INSERT INTO settings(key,value) VALUES(?,?)", list(before.items()))
    db.execute("DELETE FROM history WHERE last >= ?", (int(started),))
    if previous:
        db.execute("INSERT OR REPLACE INTO selection VALUES(1,?)", previous)
    db.commit()
    db.close()


def stop_fis(app):
    app.terminate()
    try:
        app.wait(timeout=20)
    except subprocess.TimeoutExpired:
        app.kill()
    time.sleep(4)


def fis_run(round_no):
    before, previous, tabs = fis_switch()
    started = time.time()
    # Without extensions, as every other browser runs from a fresh, empty profile.
    env = {"FIS_DEBUG_WAKE": "4", "FIS_NO_EXTENSIONS": "1", "HOME": os.environ["HOME"]}
    app = subprocess.Popen([FIS], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(SETTLE)
        find = lambda: [app.pid] + [p for p, _ in helpers(started)]
        pids = find()
        mb, failed = fp_total(pids)
        log(browser="fis", version=VERSIONS["fis"], metric="memory", run=round_no, value=round(mb, 1), unit="MB", processes=len(pids), footprint_failed=failed, note="Balanced mode, 8 sites added to the saved 6 tabs")
        cpu = idle_cpu(find)
        log(browser="fis", version=VERSIONS["fis"], metric="idle_cpu", run=round_no, value=round(cpu, 2), unit="percent of one core")
    finally:
        stop_fis(app)
        fis_restore(before, previous, tabs, started)


def fis_launch(round_no):
    t0 = time.time()
    app = subprocess.Popen([FIS], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        r = subprocess.run([WINWAIT, str(app.pid), str(t0), "30"], capture_output=True, text=True).stdout.strip()
        log(browser="fis", version=VERSIONS["fis"], metric="launch_time", run=round_no, value=float(r) if r != "timeout" else None, unit="ms", note="restores the saved session of 6 tabs; no site args")
    finally:
        stop_fis(app)


def tell(script):
    return subprocess.run(["osascript", "-e", script], capture_output=True, text=True)


def webkit_pids():
    out = subprocess.run(["ps", "-Ao", "pid=,command="], capture_output=True, text=True).stdout
    pids = []
    for line in out.splitlines():
        pid, _, cmd = line.strip().partition(" ")
        if "com.apple.WebKit." in cmd:
            pids.append(int(pid))
    safari = subprocess.run(["pgrep", "-x", "Safari"], capture_output=True, text=True).stdout.split()
    return pids + [int(x) for x in safari]


def safari_delta_run(round_no):
    """Cached WebKit processes from an earlier window get reused, so count the change in
    footprint of the Safari app plus every WebKit helper, before opening and 60 s after."""
    time.sleep(40)
    base_pids = webkit_pids()
    base_fp = fp_total(base_pids)[0]
    base_cpu = cputime(base_pids)
    started = time.time()
    r = tell(f'tell application "Safari" to make new document with properties {{URL:"{SITES[0]}"}}')
    if r.returncode != 0:
        log(browser="Safari", version=VERSIONS["Safari"], metric="memory", run=round_no, value=None, unit="MB", note="AppleScript refused: " + r.stderr.strip())
        return
    win = tell('tell application "Safari" to id of front window').stdout.strip()
    try:
        for u in SITES[1:]:
            tell(f'tell application "Safari" to tell window id {win} to make new tab with properties {{URL:"{u}"}}')
        time.sleep(SETTLE)
        pids = webkit_pids()
        after, failed = fp_total(pids)
        new = [p for p, _ in helpers(started)]
        new_fp = fp_total(new)[0]
        log(browser="Safari", version=VERSIONS["Safari"], metric="memory", run=round_no, value=round(after - base_fp, 1), unit="MB", processes=len(pids), baseline_mb=round(base_fp, 1), after_mb=round(after, 1), new_helpers_mb=round(new_fp, 1), new_helpers=len(new), footprint_failed=failed, note="delta of Safari app plus all WebKit helpers, before vs 60 s after")
        c0 = cputime(pids)
        t0 = time.time()
        time.sleep(WINDOW)
        c1 = cputime(pids)
        cpu = 100 * sum(c1[p] - c0.get(p, 0) for p in c1) / (time.time() - t0)
        log(browser="Safari", version=VERSIONS["Safari"], metric="idle_cpu", run=round_no, value=round(cpu, 2), unit="percent of one core", note="Safari app plus all WebKit helpers, window open")
    finally:
        tell(f'tell application "Safari" to close window id {win}')
        time.sleep(5)


def safari_run(round_no, measure):
    if measure == "launch":
        t0 = time.time()
        r = tell('tell application "Safari" to make new document')
        dt = (time.time() - t0) * 1000
        win = tell('tell application "Safari" to id of front window').stdout.strip()
        log(browser="Safari", version=VERSIONS["Safari"], metric="new_window_time_warm", run=round_no, value=round(dt, 1) if r.returncode == 0 else None, unit="ms", note="Safari already running; time for AppleScript make new document to return; not a cold launch")
        if r.returncode == 0:
            tell(f'tell application "Safari" to close window id {win}')
        time.sleep(3)
        return
    started = time.time()
    r = tell(f'tell application "Safari" to make new document with properties {{URL:"{SITES[0]}"}}')
    if r.returncode != 0:
        log(browser="Safari", version=VERSIONS["Safari"], metric="memory", run=round_no, value=None, unit="MB", note="AppleScript refused: " + r.stderr.strip())
        return
    win = tell('tell application "Safari" to id of front window').stdout.strip()
    try:
        for u in SITES[1:]:
            tell(f'tell application "Safari" to tell window id {win} to make new tab with properties {{URL:"{u}"}}')
        time.sleep(SETTLE)
        find = lambda: [p for p, _ in helpers(started)]
        pids = find()
        mb, failed = fp_total(pids)
        log(browser="Safari", version=VERSIONS["Safari"], metric="memory", run=round_no, value=round(mb, 1), unit="MB", processes=len(pids), footprint_failed=failed, note="new WebKit helpers only; excludes the shared Safari app process")
        cpu = idle_cpu(find)
        log(browser="Safari", version=VERSIONS["Safari"], metric="idle_cpu", run=round_no, value=round(cpu, 2), unit="percent of one core", note="new WebKit helpers only")
    finally:
        tell(f'tell application "Safari" to close window id {win}')
        time.sleep(5)


if __name__ == "__main__" and os.environ.get("PASS") == "2":
    log(event="start pass 2", versions=VERSIONS, load=os.getloadavg())
    for r in range(1, ROUNDS + 1):
        safari_delta_run(r)
        for n in CHROMIUM:
            chromium_run(n, r + 3, SITES, "memory")
    log(event="done", load=os.getloadavg())
elif __name__ == "__main__":
    log(event="start", versions=VERSIONS, load=os.getloadavg())
    for r in range(1, ROUNDS + 1):
        fis_run(r)
        safari_run(r, "memory")
        for n in CHROMIUM:
            chromium_run(n, r, SITES, "memory")
    for r in range(1, ROUNDS + 1):
        fis_launch(r)
        safari_run(r, "launch")
        for n in CHROMIUM:
            chromium_run(n, r, ["about:blank"], "launch")
    log(event="done", load=os.getloadavg())
