"""Weigh Safari on the same eight sites as scripts/weigh.py, for comparison.

Opens the sites as tabs in one new Safari window, waits, sums `footprint` over the WebKit
helper processes that started after the window was opened, and closes that window again.
Safari's own process is reported separately because it also carries the user's other
windows. Run it with fis closed. Safari uses the user's own profile and extensions.
"""
import subprocess, sys, time
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from weigh import SITES, helpers, footprint, cpu


def tell(script):
    return subprocess.run(["osascript", "-e", script], capture_output=True, text=True).stdout.strip()


started = time.time()
tell(f'tell application "Safari" to make new document with properties {{URL:"{SITES[0]}"}}')
window = tell('tell application "Safari" to id of front window')
for url in SITES[1:]:
    tell(f'tell application "Safari" to tell window id {window} to make new tab with properties {{URL:"{url}"}}')
    time.sleep(4)
try:
    time.sleep(60)
    found = helpers(started)
    pids = [pid for pid, _ in found]
    load = sum(cpu(pids) for _ in range(5) if not time.sleep(2)) / 5 if pids else 0
    content = sum(footprint(pid) for pid, kind in found if kind == "content")
    other = sum(footprint(pid) for pid, kind in found if kind == "other")
    safari = subprocess.run(["pgrep", "-x", "Safari"], capture_output=True, text=True).stdout.split()
    shell = footprint(int(safari[0])) if safari else 0
    print(f"Safari\tweb content {content:.0f} MB in {sum(1 for _, k in found if k == 'content')} new processes\tother new helpers {other:.0f} MB\tnew total {content + other:.0f} MB\tCPU {load:.1f}%\t(Safari app itself, all windows: {shell:.0f} MB)")
finally:
    tell(f'tell application "Safari" to close window id {window}')
