"""Fetch an update from loopback and exercise Sparkle's Ed25519 verifier."""
import base64
import functools
from http.server import SimpleHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
import secrets
import subprocess
import tempfile
import threading
import urllib.request

tool=Path("target/sparkle-2.10.1/bin/sign_update").resolve()
archive=Path("dist/fis.zip")
seed=base64.b64encode(secrets.token_bytes(32))
def invoke(*args):
    return subprocess.run([tool,"--ed-key-file","-",*args],input=seed,capture_output=True)
signed=invoke("-p",archive)
signed.check_returncode()
signature=signed.stdout.decode().strip()
handler=functools.partial(SimpleHTTPRequestHandler,directory=archive.parent)
with tempfile.TemporaryDirectory() as tmp,ThreadingHTTPServer(("127.0.0.1",0),handler) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    downloaded=Path(tmp)/"update.zip"
    with urllib.request.urlopen(f"http://127.0.0.1:{server.server_port}/Browser%20Lab.zip",timeout=10) as response:
        downloaded.write_bytes(response.read())
    invoke("--verify",downloaded,signature).check_returncode()
    with downloaded.open("ab") as out:out.write(b"altered")
    if invoke("--verify",downloaded,signature).returncode==0:
        raise RuntimeError("An altered archive passed verification")
    print("Signed app archive delivered over loopback and verified. Altered archive rejected.")
