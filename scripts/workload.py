import http.server

class Fixture(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        if self.path.startswith("/ready?"):
            self.server.ready.add(self.path)
            self.send_response(204); self.end_headers(); return
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"""<script>window.memory=new Uint8Array(16*1024*1024);memory.fill(19);document.title='fixture-ready';fetch('/ready'+location.search);</script><p>Static benchmark fixture</p>""")

