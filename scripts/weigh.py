"""Weigh fis: memory and CPU with the same eight sites loaded, in Relaxed and Balanced mode.

Usage: python3 scripts/weigh.py <session.sqlite3> <path to fis binary>

For each mode the script writes the mode's switches into the settings table, adds one tab
per site, launches fis with FIS_DEBUG_WAKE so every tab loads, waits for things to settle,
then sums `footprint` over fis and every WebKit helper process that started after it.
Tabs and settings are put back afterwards. Helper processes are matched by start time,
so run it with other WebKit apps left alone.
"""
import re, sqlite3, subprocess, sys, time

SITES = [
    "https://www.theverge.com/", "https://www.cnn.com/", "https://www.bbc.com/news", "https://www.reddit.com/",
    "https://www.youtube.com/", "https://en.wikipedia.org/wiki/Fish", "https://news.ycombinator.com/", "https://www.nytimes.com/",
]
MODES = {
    "Relaxed": {"mode": 0, "gpc": 0, "block": 0, "strip": 0, "https": 1, "lockdown": 0, "strict": 0, "icons": 1},
    "Balanced": {"mode": 1, "gpc": 1, "block": 1, "strip": 1, "https": 1, "lockdown": 1, "strict": 0, "icons": 1},
}


def helpers(started):
    """Pids of WebKit helper processes younger than our launch."""
    out = subprocess.run(["ps", "-Ao", "pid,etime,command"], capture_output=True, text=True).stdout
    age_limit = time.time() - started + 2
    found = []
    for line in out.splitlines():
        if "com.apple.WebKit." not in line:
            continue
        pid, etime = line.split()[:2]
        parts = [int(p) for p in re.split("[-:]", etime)]
        seconds = sum(v * m for v, m in zip(reversed(parts), (1, 60, 3600, 86400)))
        if seconds <= age_limit:
            found.append((int(pid), "content" if "WebContent" in line else "other"))
    return found


def footprint(pid):
    out = subprocess.run(["footprint", str(pid)], capture_output=True, text=True).stdout
    match = re.search(r"phys_footprint: ([\d.]+) (KB|MB|GB)", out)
    if not match:
        return 0.0
    return float(match.group(1)) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[match.group(2)]


def cpu(pids):
    out = subprocess.run(["ps", "-o", "pcpu=", "-p", ",".join(map(str, pids))], capture_output=True, text=True).stdout
    return sum(float(x) for x in out.split())


def run(database, binary, name, switches, extra=None):
    db = sqlite3.connect(database)
    before = dict(db.execute("SELECT key,value FROM settings").fetchall())
    for key, value in switches.items():
        db.execute("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", (key, value))
    profile = db.execute("SELECT profile FROM tabs ORDER BY id LIMIT 1").fetchone()[0]
    previous = db.execute("SELECT tab FROM selection").fetchone()
    tabs = [db.execute("INSERT INTO tabs(profile,url,rank) VALUES(?,?,9e9)", (profile, url)).lastrowid for url in SITES]
    db.commit()
    db.close()
    started = time.time()
    app = subprocess.Popen([binary], env={"FIS_DEBUG_WAKE": "4", "HOME": __import__("os").environ["HOME"], **(extra or {}), **{k: v for k, v in __import__("os").environ.items() if k.startswith("FIS_")}}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(90)
        found = helpers(started)
        pids = [app.pid] + [pid for pid, _ in found]
        load = sum(cpu(pids) for _ in range(5) if not time.sleep(2)) / 5
        shell = footprint(app.pid)
        content = sum(footprint(pid) for pid, kind in found if kind == "content")
        other = sum(footprint(pid) for pid, kind in found if kind == "other")
        print(f"{name}\tshell {shell:.0f} MB\tweb content {content:.0f} MB in {sum(1 for _, k in found if k == 'content')} processes\tother helpers {other:.0f} MB\ttotal {shell + content + other:.0f} MB\tCPU {load:.1f}%", flush=True)
    finally:
        app.terminate()
        app.wait(timeout=15)
        time.sleep(2)
        db = sqlite3.connect(database)
        db.executemany("DELETE FROM tabs WHERE id=?", [(t,) for t in tabs])
        db.execute("DELETE FROM settings")
        db.executemany("INSERT INTO settings(key,value) VALUES(?,?)", list(before.items()))
        db.execute("DELETE FROM history WHERE last >= ?", (int(started),))
        if previous:
            db.execute("INSERT OR REPLACE INTO selection VALUES(1,?)", previous)
        db.commit()
        db.close()


if __name__ == "__main__":
    only = sys.argv[3] if len(sys.argv) > 3 else ""
    if only == "bare":
        # No extensions and no blocklists: the closest fis gets to plain WebKit.
        run(sys.argv[1], sys.argv[2], "Relaxed, no extensions", MODES["Relaxed"], {"FIS_NO_EXTENSIONS": "1"})
        run(sys.argv[1], sys.argv[2], "Balanced, no extensions", MODES["Balanced"], {"FIS_NO_EXTENSIONS": "1"})
    else:
        for name, switches in MODES.items():
            run(sys.argv[1], sys.argv[2], name, switches)
