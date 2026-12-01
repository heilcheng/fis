"""Measure what fis sends and stores on a loopback test, without trusting documentation.

Two servers stand in for two sites: 127.0.0.1 is the page you visit, localhost is a third
party embedded in it. The script records, from the server side:
  1. whether the top-level request carries Sec-GPC: 1
  2. whether pages see navigator.globalPrivacyControl
  3. whether a third-party frame can set a cookie and read it back on a second visit
  4. whether a third-party frame keeps localStorage between visits
  5. which requests matching generic EasyList and EasyPrivacy rules reach either server,
     next to a control request that should always arrive
  6. whether an element EasyList hides is hidden
  7. whether Meta's tracking script and pixel, and a public fingerprinting library, load
     from a third-party page, next to an HTTPS control image that should load

Usage: python3 scripts/privacycheck.py <session.sqlite3> <path to fis binary>
It adds one tab to the session, launches fis for a few seconds, and removes the tab again.
"""
import sqlite3, subprocess, sys, threading, time, urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

seen = {}


class Site(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def page(self, body):
        data = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        url = urllib.parse.urlparse(self.path)
        query = dict(urllib.parse.parse_qsl(url.query))
        if url.path == "/":
            visit = query.get("visit", "1")
            if visit == "1":
                seen["gpc_header"] = self.headers.get("Sec-GPC", "absent")
            other = f"http://localhost:{self.server.other}"
            again = "" if visit != "1" else "setTimeout(()=>location.href='/?visit=2',1500);"
            # Generic rules: '.php?ad=' is in EasyList, the other two in EasyPrivacy.
            probes = ["/control.gif", "/x.php?ad=1", "/a-click-tracker.gif", "/collect?v=1&t=pageview&x=1"]
            images = "".join(f"<img src='{base}{path}'>" for base in ("", other) for path in probes)
            # Real third-party trackers. A blocked request never leaves the machine.
            # A no-cors fetch resolves whenever the request is allowed out, whatever comes
            # back, and rejects when the browser blocks it. example.com is the control.
            targets = {
                "real_control": "https://example.com/",
                "real_meta_script": "https://connect.facebook.net/en_US/fbevents.js",
                "real_meta_pixel": "https://www.facebook.com/tr?id=0&ev=PageView&noscript=1",
                "real_instagram_embed": "https://www.instagram.com/embed.js",
                "real_fingerprint_library": "https://openfpcdn.io/fingerprintjs/v4",
                "real_google_analytics": "https://www.google-analytics.com/analytics.js",
                "real_doubleclick_ads": "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            }
            real = "<script>" + "".join(
                f"fetch('{url}',{{mode:'no-cors'}}).then(()=>new Image().src='/note?{key}=allowed',()=>new Image().src='/note?{key}=blocked');"
                for key, url in targets.items()) + "</script>"
            hidden = ("<div class='ad--banner' id='cosmetic'>ad</div>"
                      "<script>addEventListener('load',()=>new Image().src='/note?cosmetic_display='+getComputedStyle(document.getElementById('cosmetic')).display)</script>")
            self.page(f"<title>privacy-check {visit}</title>{images if visit == '2' else ''}{real if visit == '2' else ''}{hidden if visit == '2' else ''}<iframe src='{other}/frame?visit={visit}'></iframe>"
                      f"<script>new Image().src='/note?gpc_script='+navigator.globalPrivacyControl;{again}</script>")
        elif url.path == "/frame":
            visit = query.get("visit", "1")
            self.page("<script>let before=document.cookie,stored=null;try{stored=localStorage.getItem('k')}catch(e){stored='blocked'}"
                      "document.cookie='tp=1; path=/; max-age=600';try{localStorage.setItem('k','1')}catch(e){}"
                      f"new Image().src='/note?v{visit}_cookie_before='+encodeURIComponent(before||'none')+'&v{visit}_cookie_after='+encodeURIComponent(document.cookie||'none')+'&v{visit}_storage_before='+stored;</script>")
        elif url.path == "/note":
            seen.update(query)
            self.page("")
        elif url.path in ("/control.gif", "/x.php", "/a-click-tracker.gif", "/collect"):
            party = self.server.party
            seen[f"arrived_{party}_party{url.path}"] = "yes"
            self.page("")
        else:
            self.page("")


def serve(host):
    server = ThreadingHTTPServer((host, 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def main():
    database, binary = sys.argv[1], sys.argv[2]
    # A first run after new lists are added gives fis time to fetch and compile them.
    first, third = serve("127.0.0.1"), serve("localhost")
    first.other, third.other = third.server_port, first.server_port
    first.party, third.party = "first", "third"
    db = sqlite3.connect(database)
    profile = db.execute("SELECT profile FROM tabs ORDER BY id LIMIT 1").fetchone()[0]
    previous = db.execute("SELECT tab FROM selection").fetchone()
    tab = db.execute("INSERT INTO tabs(profile,url) VALUES(?,?)", (profile, f"http://127.0.0.1:{first.server_port}/")).lastrowid
    db.execute("INSERT OR REPLACE INTO selection VALUES(1,?)", (tab,))
    db.commit()
    db.close()
    app = subprocess.Popen([binary], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(float(sys.argv[3]) if len(sys.argv) > 3 else 13)
    finally:
        app.terminate()
        app.wait(timeout=10)
        db = sqlite3.connect(database)
        db.execute("DELETE FROM tabs WHERE id=?", (tab,))
        db.execute("DELETE FROM history WHERE url LIKE 'http://127.0.0.1:%'")
        if previous:
            db.execute("INSERT OR REPLACE INTO selection VALUES(1,?)", previous)
        db.commit()
        db.close()
    for key in sorted(k for k in seen if not k.startswith("arrived_")):
        print(f"{key}\t{seen[key]}")
    for party in ("first", "third"):
        for path in ("/control.gif", "/x.php", "/a-click-tracker.gif", "/collect"):
            seen.setdefault(f"arrived_{party}_party{path}", "no")
    for key in sorted(k for k in seen if k.startswith("arrived_")):
        print(f"{key}\t{seen[key]}")
    if len(seen) <= 8:
        print("no page requests reached the test servers")


if __name__ == "__main__":
    main()
