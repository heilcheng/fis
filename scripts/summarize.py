"""Summarize the native benchmark transcript, preserving incomplete footprints."""
import argparse
import json
import math
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("transcript", type=Path)
args = parser.parse_args()
timings = []
samples = []
markers = {}
for line in args.transcript.read_text().splitlines():
    if line.startswith("{"):
        observation = json.loads(line)
        members = observation["members"]
        missing = [m["pid"] for m in members if m["bytes"] is None]
        measured = sum(m["bytes"] for m in members if m["bytes"] is not None)
        samples.append({
            "stage": observation["stage"],
            "member_count": len(members),
            "measured_mib": round(measured / 2**20, 2),
            "complete_footprint_mib": None if missing else round(measured / 2**20, 2),
            "missing_pids": missing,
            "cpu_one_core_pct": observation["cpu_one_core_pct"],
            "energy_impact_per_s": observation["energy_impact_per_s"],
        })
    elif line.startswith("warm_selection_us,"):
        timings.append(int(line.split(",")[1]))
    elif line.startswith(("window_ready_ms,", "launchservices_to_visible_signal_ms,", "complete,")):
        key, value = line.split(",")
        markers[key] = int(value)
timings.sort()
print(json.dumps({
    "transcript": args.transcript.name,
    "markers": markers,
    "selection_samples": len(timings),
    "p95_selection_us": timings[math.ceil(.95*len(timings))-1] if timings else None,
    "samples": samples,
}, indent=2))
if markers.get("complete") != 1:
    raise SystemExit("Missing completion marker")
