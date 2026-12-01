"""Extend scripts/bench-browsers.py to more browsers with the same method.

Usage: python3 scripts/bench-browsers-more.py <name> <out.jsonl> <scratch dir> <winwait binary> <apps dir> <rounds> [probe]

Imports bench-browsers.py and reuses its chromium_run (Opera, Vivaldi, Arc), log, idle_cpu,
fp_total, descendants and the eight sites. Adds a Firefox family runner (Firefox, LibreWolf,
Mullvad Browser, Tor Browser: `-profile <temp> -no-remote`) and a WebKit runner for the
DuckDuckGo browser, which has no profile flag, so its helpers are matched by start time as
for fis. Per browser: <rounds> memory runs (60 s settle, then 30 s CPU) and <rounds> launch
runs (about:blank, first window seen by CoreGraphics). With `probe` it only launches once,
prints what it sees and stops.
"""
import importlib.util, json, os, shutil, signal, subprocess, sys, tempfile, time

NAME, OUT, SCRATCH, WINWAIT, APPS, ROUNDS = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5], int(sys.argv[6])
PROBE = len(sys.argv) > 7 and sys.argv[7] == "probe"
here = os.path.dirname(os.path.abspath(__file__))
sys.argv = ["bench-browsers.py", OUT, SCRATCH, WINWAIT, "unused.sqlite3", str(ROUNDS)]
spec = importlib.util.spec_from_file_location("bench_browsers", os.path.join(here, "bench-browsers.py"))
bb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bb)
from weigh import SITES, helpers

# name: (kind, app bundle, binary relative to Contents/MacOS)
CFG = {
    "Firefox": ("gecko", "Firefox.app", "firefox"),
    "LibreWolf": ("gecko", "LibreWolf.app", "librewolf"),
    "Mullvad Browser": ("gecko", "Mullvad Browser.app", "mullvadbrowser"),
    "Tor Browser": ("gecko", "Tor Browser.app", "firefox"),
    "Opera": ("chromium", "Opera.app", "Opera"),
    "Vivaldi": ("chromium", "Vivaldi.app", "Vivaldi"),
    "Arc": ("chromium", "Arc.app", "Arc"),
    "DuckDuckGo": ("webkit", "DuckDuckGo.app", "DuckDuckGo"),
}
kind, app, exe = CFG[NAME]
APP = os.path.join(APPS, app)
BIN = os.path.join(APP, "Contents/MacOS", exe)
VER = bb.version(APP)
NOTE = {"Tor Browser": "routes through Tor, network timing not comparable"}.get(NAME, "")
os.makedirs(os.path.join(SCRATCH, "bench-profiles"), exist_ok=True)
log = bb.log
log(event="start " + NAME, version=VER, load=os.getloadavg())


def tagged(tag):
    return sorted(p for p, _, c in bb.ps_table() if tag in c)


def kill_tag(tag):
    for _ in range(4):
        left = tagged(tag)
        if not left:
            return
        for pid in left:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        time.sleep(2)


def prefs_for(tag):
    if NAME == "Tor Browser":
        # skip the connect wizard so Tor starts on its own; no account is involved
        with open(os.path.join(tag, "user.js"), "w") as f:
            f.write('user_pref("torbrowser.settings.quickstart.enabled", true);\n')


# Tor Browser waits at its connect screen the first time a profile is used, even with
# Quickstart on. FIS_TOR_PROFILE names a profile that has been launched once, and each
# run starts from a fresh copy of it, so Tor connects by itself like any other launch.
TOR_SEED = os.environ.get("FIS_TOR_PROFILE", "")


def gecko_run(rnd, urls, measure):
    tag = tempfile.mkdtemp(prefix=NAME.split()[0].lower() + "-", dir=os.path.join(SCRATCH, "bench-profiles"))
    if NAME == "Tor Browser" and TOR_SEED:
        shutil.rmtree(tag)
        shutil.copytree(TOR_SEED, tag, ignore=shutil.ignore_patterns("lock", ".parentlock"))
    prefs_for(tag)
    proc = subprocess.Popen([BIN, "-profile", tag, "-no-remote", *urls], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    t0 = time.time()

    def find():
        roots = tagged(tag)
        s = set(roots)
        for r in roots:
            s.update(bb.descendants(r))
        return sorted(s)

    try:
        if measure == "launch":
            r = subprocess.run([WINWAIT, str(proc.pid), str(t0), "30"], capture_output=True, text=True).stdout.strip()
            log(browser=NAME, version=VER, metric="launch_time", run=rnd, value=float(r) if r != "timeout" else None, unit="ms", note=NOTE or ("" if r != "timeout" else "no window within 30 s"))
            return
        time.sleep(max(0, bb.SETTLE - (time.time() - t0)))
        pids = find()
        if not pids:
            log(browser=NAME, version=VER, metric="memory", run=rnd, value=None, unit="MB", note="no process with the temp profile")
            return
        mb, failed = bb.fp_total(pids)
        log(browser=NAME, version=VER, metric="memory", run=rnd, value=round(mb, 1), unit="MB", processes=len(pids), footprint_failed=failed, launcher_pid_alive=proc.poll() is None, note=NOTE)
        cpu = bb.idle_cpu(find)
        log(browser=NAME, version=VER, metric="idle_cpu", run=rnd, value=round(cpu, 2), unit="percent of one core", note=NOTE)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            pass
        time.sleep(3)
        kill_tag(tag)
        shutil.rmtree(tag, ignore_errors=True)


class Opened:
    """A Mac app started through Launch Services with `open`, as Finder starts it, so the
    addresses arrive as open-URL events. A Mac app ignores addresses given as arguments."""

    def __init__(self, urls):
        # Started first, then handed the addresses: DuckDuckGo drops addresses that
        # arrive with the launch itself.
        subprocess.run(["open", "-a", APP], check=False)
        self.pid = 0
        for _ in range(400):
            found = subprocess.run(["pgrep", "-n", "-f", BIN], capture_output=True, text=True).stdout.split()
            if found:
                self.pid = int(found[-1])
                break
            time.sleep(0.01)
        if urls:
            time.sleep(3)
            subprocess.run(["open", "-a", APP, *urls], check=False)

    def terminate(self):
        if self.pid:
            try:
                os.kill(self.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass

    def wait(self, timeout=20):
        end = time.time() + timeout
        while self.pid and time.time() < end:
            try:
                os.kill(self.pid, 0)
            except ProcessLookupError:
                return
            time.sleep(0.2)
        raise subprocess.TimeoutExpired("open", timeout)

    def kill(self):
        if self.pid:
            try:
                os.kill(self.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass


def webkit_run(rnd, urls, measure):
    started = time.time()
    t0 = time.time()
    proc = Opened(urls)
    find = lambda: [proc.pid] + [p for p, _ in helpers(started)]
    try:
        if measure == "launch":
            r = subprocess.run([WINWAIT, str(proc.pid), str(t0), "30"], capture_output=True, text=True).stdout.strip()
            log(browser=NAME, version=VER, metric="launch_time", run=rnd, value=float(r) if r != "timeout" else None, unit="ms", note="" if r != "timeout" else "no window within 30 s")
            return
        time.sleep(max(0, bb.SETTLE - (time.time() - t0)))
        pids = find()
        mb, failed = bb.fp_total(pids)
        log(browser=NAME, version=VER, metric="memory", run=rnd, value=round(mb, 1), unit="MB", processes=len(pids), footprint_failed=failed, note="app plus WebKit helpers started after launch")
        cpu = bb.idle_cpu(find)
        log(browser=NAME, version=VER, metric="idle_cpu", run=rnd, value=round(cpu, 2), unit="percent of one core", note="app plus WebKit helpers started after launch")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            proc.kill()
        time.sleep(4)


if kind == "chromium":
    bb.CHROMIUM[NAME] = BIN
    bb.VERSIONS[NAME] = VER
    run = lambda rnd, urls, m: bb.chromium_run(NAME, rnd, urls, m)
elif kind == "gecko":
    run = gecko_run
else:
    run = webkit_run

if PROBE:
    tag = None
    t0 = time.time()
    if kind == "gecko":
        tag = tempfile.mkdtemp(prefix="probe-", dir=os.path.join(SCRATCH, "bench-profiles"))
        prefs_for(tag)
        proc = subprocess.Popen([BIN, "-profile", tag, "-no-remote", *SITES[:2]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    elif kind == "chromium":
        tag = tempfile.mkdtemp(prefix="probe-", dir=os.path.join(SCRATCH, "bench-profiles"))
        proc = subprocess.Popen([BIN, f"--user-data-dir={tag}", "--no-first-run", "--no-default-browser-check", *SITES[:2]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    else:
        proc = subprocess.Popen([BIN, *SITES[:2]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(35)
    subprocess.run(["osascript", "-e", f'tell application "System Events" to set frontmost of first process whose unix id is {proc.pid} to true'], capture_output=True)
    time.sleep(2)
    subprocess.run(["screencapture", "-x", os.path.join(SCRATCH, f"probe-{NAME.replace(' ', '_')}.png")])
    print("alive", proc.poll() is None, "tagged", len(tagged(tag)) if tag else "n/a", "desc", len(bb.descendants(proc.pid)))
    proc.terminate()
    time.sleep(5)
    if tag:
        kill_tag(tag)
        shutil.rmtree(tag, ignore_errors=True)
    sys.exit(0)

for r in range(1, ROUNDS + 1):
    run(r, SITES, "memory")
for r in range(1, ROUNDS + 1):
    run(r, ["about:blank"], "launch")
log(browser=NAME, version=VER, metric="app_size_on_disk", run=1, value=round(int(subprocess.run(["du", "-sk", APP], capture_output=True, text=True).stdout.split()[0]) / 1024, 1), unit="MB")
log(event="done " + NAME, load=os.getloadavg())
