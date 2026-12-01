"""Match the app PID to its macOS resource coalition, then read each member's footprint."""
import ctypes
import json
import plistlib
import subprocess

def footprint(pid):
    buf=ctypes.create_string_buffer(256)
    lib=ctypes.CDLL("/usr/lib/libproc.dylib")
    if lib.proc_pid_rusage(pid,0,ctypes.byref(buf))==0:
        return int.from_bytes(buf.raw[72:80],"little") or None
    return None

def sample(root,label):
    cmd=["sudo","-n","powermetrics","-n","1","-i","500","--samplers","tasks,cpu_power,gpu_power","--show-initial-usage","--show-process-coalition","--show-process-energy","-f","plist"]
    stream=subprocess.check_output(cmd,stderr=subprocess.DEVNULL,timeout=20)
    reports=[plistlib.loads(part.strip()) for part in stream.split(b"\x00") if part.strip()]
    report=reports[-1]
    for group in report["coalitions"]:
        if not any(t["pid"]==root for t in group["tasks"]):continue
        all_tasks={t["pid"]:t for observation in reports for coalition in observation["coalitions"] if coalition.get("id")==group["id"] for t in coalition["tasks"]}
        members=[dict(name=t["name"],pid=t["pid"],bytes=footprint(t["pid"])) for t in all_tasks.values()]
        if "browser" not in group["name"].lower() or "lab" not in group["name"].lower():
            raise RuntimeError("Unexpected app coalition "+group["name"])
        net=[{key:task.get(key) for key in ("pid","name","bytes_sent","bytes_received")} for coalition in reports[0]["coalitions"] if coalition.get("id")==group["id"] for task in coalition["tasks"]]
        print(json.dumps(dict(stage=label,coalition=group["id"],coalition_name=group["name"],members=members,initial_network_ledgers=net,cpu_one_core_pct=group["cputime_ms_per_s"]/10,energy_impact_per_s=group["energy_impact_per_s"],machine_cpu_mw=report["processor"].get("cpu_power"),machine_gpu_mw=report["gpu"].get("gpu_power"),elapsed_ns=report["elapsed_ns"])),flush=True)
        return
    raise RuntimeError("app coalition missing")
