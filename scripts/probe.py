"""Exercise a persistent HTTP cookie across web views, profiles and process relaunches."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from http.cookies import SimpleCookie
import pathlib
import json
import argparse
import secrets
import subprocess
import threading
import uuid

token = secrets.token_hex(16)
seen = []

class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != "/capabilities":
            self.send_error(404)
            return
        data=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        print("Capability report", data, flush=True)
        self.send_response(204)
        self.end_headers()

    def do_GET(self):
        if self.path == "/rtc":
            self.send_response(200)
            self.send_header("Content-Type","text/html")
            self.end_headers()
            self.wfile.write(pathlib.Path("experiments/compat/rtc.html").read_bytes())
            return
        seen.append(self.path)
        self.send_response(200)
        self.send_header("Cache-Control", "no-store")
        if self.path == "/login":
            self.send_header("Set-Cookie", f"lab={token}; Max-Age=3600; HttpOnly; SameSite=Strict; Path=/")
        self.send_header("Content-Type", "text/html" if self.path in ("/login", "/account") else "image/gif")
        self.end_headers()
        cookie = SimpleCookie(self.headers.get("Cookie", ""))
        valid = self.path == "/login" or ("lab" in cookie and cookie["lab"].value == token)
        title = "signed-in" if valid else "guest"
        if self.path in ("/login", "/account"):
            self.wfile.write(f'<title>{title}</title><img src="/control.gif"><img src="/fis-tracker.gif">'.encode())

with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    profiles = [str(uuid.uuid4()), str(uuid.uuid4())]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--capabilities", action="store_true")
    modes.add_argument("--immediate", action="store_true")
    modes.add_argument("--quick-quit", action="store_true")
    parser.add_argument("--relaunches", type=int, default=1)
    args = parser.parse_args()
    if args.relaunches < 1:
        parser.error("--relaunches must be positive")
    writer = "immediate" if args.immediate else "quick-quit" if args.quick_quit else "write"
    stages = ["capabilities"] if args.capabilities else [writer] + ["read"] * args.relaunches
    for index, stage in enumerate(stages):
        if stage == "read":
            print(f"Relaunch {index} of {args.relaunches}", flush=True)
        subprocess.run([args.executable, "--probe", stage, str(server.server_port), *profiles], check=True, timeout=100)
    if stages==["capabilities"]:
        raise SystemExit(0)
    if seen.count("/control.gif") != 3 + 2 * args.relaunches or "/fis-tracker.gif" in seen:
        raise SystemExit(f"unexpected fixture traffic {seen}")
    print("allowed control requests", seen.count("/control.gif"))
    print("blocked fixture requests reaching server", seen.count("/fis-tracker.gif"))
