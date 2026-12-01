"""Exercise a synthetic two-origin OAuth code flow with PKCE. No external accounts."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, parse_qs, urlencode
import base64
import hashlib
import json
import secrets
import subprocess
import sys
import threading
import uuid

state=secrets.token_urlsafe(20)
verifier=secrets.token_urlsafe(48)
challenge=base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
issued=None
events=[]
class Route(BaseHTTPRequestHandler):
    def log_message(self,*args):pass
    def redirect(self,destination):
        self.send_response(302);self.send_header("Location",destination);self.end_headers()
    def html(self,body):
        self.send_response(200);self.send_header("Content-Type","text/html");self.end_headers()
        self.wfile.write(body.encode())
class Provider(Route):
    def do_GET(self):
        global issued
        parsed=urlsplit(self.path)
        q=parse_qs(parsed.query)
        if parsed.path!="/authorize" or q!={"client_id":["fis"],"response_type":["code"],"state":[state],"code_challenge":[challenge],"code_challenge_method":["S256"],"redirect_uri":[callback]}:
            self.send_error(400);return
        issued=secrets.token_urlsafe(25)
        events.append("authorize")
        self.redirect(callback+"?"+urlencode({"code":issued,"state":state}))
    def do_POST(self):
        global issued
        q=parse_qs(self.rfile.read(int(self.headers["Content-Length"])).decode())
        if self.path!="/token" or issued is None or q!={"code":[issued],"code_verifier":[verifier],"grant_type":["authorization_code"],"redirect_uri":[callback]}:
            self.send_error(400);return
        issued=None;events.append("token exchange")
        self.send_response(200);self.end_headers();self.wfile.write(b'{"access_token":"local-fixture"}')
class Client(Route):
    def do_GET(self):
        parsed=urlsplit(self.path)
        if parsed.path=="/oauth":
            self.redirect(provider+"/authorize?"+urlencode(dict(client_id="fis",response_type="code",state=state,code_challenge=challenge,code_challenge_method="S256",redirect_uri=callback)))
        elif parsed.path=="/callback":
            q=parse_qs(parsed.query)
            if q.get("state")!=[state] or not q.get("code"):
                self.send_error(400);return
            import urllib.request
            body=urlencode(dict(grant_type="authorization_code",code=q["code"][0],code_verifier=verifier,redirect_uri=callback)).encode()
            with urllib.request.urlopen(provider+"/token",data=body,timeout=3) as r:
                if json.load(r)["access_token"]!="local-fixture":raise ValueError("bad token")
            self.html("<title>oauth-returned</title>")
        else:self.send_error(404)

with ThreadingHTTPServer(("127.0.0.1",0),Provider) as auth, ThreadingHTTPServer(("127.0.0.1",0),Client) as client:
    provider=f"http://localhost:{auth.server_port}"
    callback=f"http://127.0.0.1:{client.server_port}/callback"
    for server in (auth,client):threading.Thread(target=server.serve_forever,daemon=True).start()
    subprocess.run([sys.argv[1],"--probe","oauth",str(client.server_port),str(uuid.uuid4()),str(uuid.uuid4())],check=True,timeout=40)
    assert events==["authorize","token exchange"] and issued is None
    print("Two-origin callback, state check and single-use PKCE code exchange passed")
