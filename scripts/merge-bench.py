"""Fold the extra browser runs from bench-browsers-more.py into site/src/bench.json.

Usage: python3 scripts/merge-bench.py <more.jsonl>

Takes the median, min and max of each browser's runs per measure and adds or replaces
that browser's row. Rows already in bench.json for other browsers are left as they are.
"""
import json, statistics, sys

KEYS = {"memory": "memory", "idle_cpu": "cpu", "app_size_on_disk": "size", "launch_time": "launch"}
runs = {}
version = {}
for line in open(sys.argv[1]):
    r = json.loads(line)
    key = KEYS.get(r.get("metric"))
    if not key or r.get("value") is None or not r.get("browser"):
        continue
    runs.setdefault((r["browser"], key), []).append(float(r["value"]))
    version[r["browser"]] = r.get("version", "")

path = "site/src/bench.json"
bench = json.load(open(path))
for m in bench["metrics"]:
    for (browser, key), values in sorted(runs.items()):
        if key != m["key"]:
            continue
        row = {"browser": browser, "version": version[browser], "median": round(statistics.median(values), 1), "min": round(min(values), 1), "max": round(max(values), 1), "runs": len(values)}
        m["rows"] = [x for x in m["rows"] if x["browser"] != browser] + [row]
json.dump(bench, open(path, "w"), indent=1)
for (browser, key), values in sorted(runs.items()):
    print(f"{browser:16} {key:7} n={len(values)} median={statistics.median(values):.1f}")
