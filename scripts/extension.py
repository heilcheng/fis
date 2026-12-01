from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
import threading

fixture = Path("experiments/extension/fixture").resolve()
subprocess.run(["xcrun","clang","-fobjc-arc","-framework","AppKit","-framework","WebKit","experiments/extension/probe.m","-o","target/extension-probe"],check=True)
with ThreadingHTTPServer(("127.0.0.1",0),partial(SimpleHTTPRequestHandler,directory=fixture)) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    subprocess.run(["target/extension-probe",str(fixture),f"http://127.0.0.1:{server.server_port}/"],check=True,timeout=30)
