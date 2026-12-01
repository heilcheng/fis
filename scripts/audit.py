"""Query OSV with only public crate names and locked versions."""
import json
import pathlib
import tomllib
import sys
import urllib.request
lock = tomllib.loads(pathlib.Path(sys.argv[1] if len(sys.argv)>1 else "Cargo.lock").read_text())
packages = [p for p in lock["package"] if "source" in p]
queries = [{"package": {"name": p["name"], "ecosystem": "crates.io"}, "version": p["version"]} for p in packages]
body = json.dumps({"queries": queries}).encode()
request = urllib.request.Request("https://api.osv.dev/v1/querybatch", data=body, headers={"Content-Type": "application/json"})
with urllib.request.urlopen(request, timeout=30) as response:
    results = json.load(response)["results"]
if len(results) != len(queries):
    raise ValueError("incomplete advisory response")
print(json.dumps([dict(q, **r) for q, r in zip(queries, results)], indent=2))
