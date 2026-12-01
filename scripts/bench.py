"""Launch an independent app coalition and observe the 100-row restore and ten-view workload."""
import http.server
from ledger import sample
from workload import Fixture
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time

with http.server.ThreadingHTTPServer(("127.0.0.1",0),Fixture) as server,tempfile.TemporaryDirectory() as logs:
    server.ready=set()
    threading.Thread(target=server.serve_forever,daemon=True).start()
    path=Path(logs)/"stdout";path.touch()
    errors=Path(logs)/"stderr"
    idle="--idle" in sys.argv[2:]
    soak=int(sys.argv[2]) if len(sys.argv)>2 and not idle else 0
    start=time.monotonic()
    app=subprocess.Popen(["open","-n","-W","--stdout",str(path),"--stderr",str(errors),sys.argv[1],"--args",*(["--idle-audit"] if idle else ["--benchmark",str(server.server_port),str(soak)])])
    finished=False
    with path.open() as stream:
        while time.monotonic()-start<120+soak:
            line=stream.readline()
            if not line:
                if app.poll() is not None:break
                time.sleep(.01);continue
            print(line.strip(),flush=True)
            key,value=line.strip().split(",",1)
            if key=="app_pid":root=int(value)
            if key=="window_ready_ms":print("launchservices_to_visible_signal_ms",round(1000*(time.monotonic()-start)),sep=",")
            if key=="sample":sample(root,value)
            if key=="complete":finished=True
    if not finished or len(server.ready)!=(0 if idle else 10):
        raise SystemExit("Incomplete run: "+(errors.read_text() if errors.exists() else "no stderr"))
