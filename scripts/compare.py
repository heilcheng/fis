"""Run identical ten-page allocations in fresh browser profiles. Record process-tree footprint."""
from workload import Fixture
from http.server import ThreadingHTTPServer
from pathlib import Path
import ctypes
import json
import subprocess
import tempfile
import threading
import time
import urllib.request
import urllib.error
import socket
import os

def tree(root):
    rows = subprocess.check_output(["ps","-axo","pid=,ppid="],text=True)
    pairs = [tuple(map(int,row.split())) for row in rows.splitlines()]
    known = {root}
    while new := {pid for pid,parent in pairs if parent in known}-known:
        known.update(new)
    return sorted(known)

def ledgers(root):
    lib=ctypes.CDLL("/usr/lib/libproc.dylib")
    result={}
    for pid in tree(root):
        buf=ctypes.create_string_buffer(256)
        if lib.proc_pid_rusage(pid,0,ctypes.byref(buf))==0:
            result[pid]=[int.from_bytes(buf.raw[i:i+8],"little") for i in (16,24,72)]
    return result

def safari(urls):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1",0))
        port=sock.getsockname()[1]
    driver=subprocess.Popen(["/usr/bin/safaridriver","-p",str(port)])
    endpoint=f"http://127.0.0.1:{port}"
    def call(path,data=None,method="POST"):
        req=urllib.request.Request(endpoint+path,method=method,data=json.dumps(data or {}).encode() if method=="POST" else None,headers={"Content-Type":"application/json"})
        with urllib.request.urlopen(req,timeout=20) as r:return json.load(r)["value"]
    session=None
    try:
        time.sleep(1)
        session=call("/session",{"capabilities":{"alwaysMatch":{"browserName":"Safari"}}})["sessionId"]
        base=f"/session/{session}"
        for i,url in enumerate(urls):
            if i:
                handle=call(base+"/window/new",{"type":"tab"})["handle"]
                call(base+"/window",{"handle":handle})
            call(base+"/url",{"url":url})
        print("Safari fixture tabs loaded",len(urls))
    except urllib.error.HTTPError as e:
        print("Safari WebDriver",e.code,e.read().decode())
    finally:
        if session:call("/session/"+session,method="DELETE")
        driver.terminate();driver.wait()

with ThreadingHTTPServer(("127.0.0.1",0),Fixture) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    urls=[f"http://127.0.0.1:{server.server_port}/bench?tab={i}" for i in range(1,11)]
    server.ready=set()
    safari(urls)
    for name in ("Google Chrome","Brave Browser","Microsoft Edge"):
        binary=Path("/Applications")/(name+".app")/"Contents/MacOS"/name
        if not binary.exists():continue
        server.ready=set()
        with tempfile.TemporaryDirectory(prefix="fis-") as directory:
            p=subprocess.Popen([str(binary),"--user-data-dir="+directory,"--no-first-run","--no-default-browser-check",*urls],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            try:
                deadline=time.monotonic()+35
                while time.monotonic()<deadline and len(server.ready)<10 and p.poll() is None:
                    time.sleep(.1)
                if len(server.ready)!=10:
                    print(name,"incomplete fixture loads",len(server.ready));continue
                time.sleep(3)
                first=ledgers(p.pid);t=time.monotonic()
                time.sleep(2)
                last=ledgers(p.pid);duration=time.monotonic()-t
                tick=ctypes.c_uint32*2
                ratio=tick()
                ctypes.CDLL(None).mach_timebase_info(ctypes.byref(ratio))
                ticks=sum(sum(last[pid][:2])-sum(first[pid][:2]) for pid in first.keys() & last.keys())
                print(json.dumps(dict(browser=name,ready=len(server.ready),phys_footprint_bytes=sum(v[2] for v in last.values()),cpu_one_core_pct=100*ticks*ratio[0]/ratio[1]/1e9/duration,raw_start=first,raw_end=last)),flush=True)
            finally:
                p.terminate()
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    p.kill();p.wait(timeout=5)
