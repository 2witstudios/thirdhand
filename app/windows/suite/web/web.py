"""The test page in a Chrome of its own, with an empty profile, so nobody's own browser is touched."""
import http.server, json, pathlib, queue, sys, tempfile, threading, time, shutil
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import here; from here import CHROME_ID, chrome_down, chrome_up, front_app, quiet
HERE = pathlib.Path(__file__).parent
def pdf():
    text = b"BT /F1 24 Tf 40 100 Td (Invoice words) Tj ET"
    parts = [b"<</Type/Catalog/Pages 2 0 R>>", b"<</Type/Pages/Kids[3 0 R]/Count 1>>", b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 400 200]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>",
             b"<</Length %d>>stream\n%s\nendstream" % (len(text), text), b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>"]
    out, at = b"%PDF-1.4\n", []
    for i, p in enumerate(parts, 1): at.append(len(out)); out += b"%d 0 obj%s endobj\n" % (i, p)
    x = len(out); return out + b"xref\n0 6\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % a for a in at) + b"trailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % x
class Web:
    def __init__(self, page="", **browser):
        self.state, self.asked, self.goes, self.posts, self.sent, self.did, self.again = {}, [], queue.Queue(), [], [], [], threading.Event(); web = self; self.rest, self.picture = threading.Event(), threading.Event(); self.parks = 0  # so many pages that ask what to do next never hear
        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def do_GET(self):
                web.asked.append((round(time.time(), 1), self.path))
                if self.path in ("/slow", "/picture"): return self.slow()
                if self.path == "/later-inner": time.sleep(9); self.path = "/inner"
                if self.path == "/goes" and web.parks: web.parks -= 1; return threading.Event().wait()
                if self.path == "/goes": where = web.goes.get(); web.sent.append(time.perf_counter()); self.send_response(200); self.end_headers(); return self.wfile.write(where.encode())
                if self.path.startswith("/till"): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); return self.wfile.write(b"<!doctype html><title>Till</title><button>Pay now</button>")
                if self.path == "/again": web.again.wait(); web.again.clear(); self.send_response(200); return self.end_headers()
                if self.path == "/other": self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); return self.wfile.write(b'''<!doctype html><title>Other tab</title><button onclick="fetch('/', {method: 'POST', body: JSON.stringify({what: 'paid', n: 0, seen: document.visibilityState})})">Pay the other</button>''')
                if self.path == "/a.pdf": self.send_response(200); self.send_header("Content-Type", "application/pdf"); self.end_headers(); return self.wfile.write(pdf())
                if self.path == "/mine": self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); return self.wfile.write(b'<!doctype html><title>Mine</title><textarea autofocus aria-label="Mine" style="position:fixed;inset:0" oninput="document.title=value">their words</textarea>')
                # A server that takes a second: `held` before it says anything, and `half` with the first line there.
                if "held=" in self.path: time.sleep(1)
                if "half=" in self.path: first, rest = (HERE / "undrawn.html").read_bytes().split(b"\n", 1); self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(first); self.wfile.flush(); time.sleep(1); return self.wfile.write(rest)
                ok = {"/": "page.html", "/leaves": "away.html", "/new": "away.html", "/undrawn": "undrawn.html", "/lists": "lists.html", "/few": "lists.html", "/left": "left.html", "/writable": "writable.html", "/outer": "outer.html", "/inner": "inner.html"}.get(self.path.split("?")[0]); self.send_response(200 if ok else 404); self.send_header("Content-Type", "text/html"); self.end_headers()
                if ok: self.wfile.write((HERE / ok).read_bytes())
            def slow(self):
                # Half a page, the rest when the test says so, and then its picture.
                if self.path == "/picture": web.picture.wait(30); self.send_response(404); return self.end_headers()
                self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers()
                self.wfile.write(b"<!doctype html><title>Slow Store</title>"); self.wfile.flush(); web.rest.wait(30)
                self.wfile.write(b'<h1>Here at last</h1><button>Buy nothing</button><img src="/picture" alt="A picture">'
                                 + f'<iframe src="http://localhost:{web.server.server_port}/till?key=secret"></iframe><iframe src="data:text/html,<title>Nobody</title><button>Whose is it</button>"></iframe>'.encode())
            def do_POST(self):
                if self.path == "/did": web.did.append(json.loads(self.rfile.read(int(self.headers["Content-Length"])))); self.send_response(204); return self.end_headers()
                web.asked.append((round(time.time(), 3), "its state")); came = time.perf_counter(); web.state = {**json.loads(self.rfile.read(int(self.headers["Content-Length"]))), "came": came}; web.posts.append((time.time(), web.state)); self.send_response(204); self.end_headers()
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_port}/"; self.profile = tempfile.mkdtemp(prefix="thirdhand-chrome-")
        if not quiet(): raise SystemExit("someone is using the computer, and a new Chrome would come forward")
        pid, hand_back = chrome_up(self.profile, self.url + page, **browser)
        end = time.time() + 20
        while not self.state and time.time() < end: time.sleep(.05)
        if not self.state: why = self.why(pid); self.close(); raise SystemExit(why)
        self.pid = pid()
        # A new Chrome brings itself forward: hand the front back, so the tests run behind it.
        hand_back(); time.sleep(.6)
    def why(self, pid):
        """What there was instead of the page. On a hosted machine a picture is kept too."""
        front, runs = front_app(), here.ours[self.profile].poll() is None
        here.keep("the test Chrome didn't open", asked=self.asked, front=front, programs={n: sorted(p) for n, p in here.names().items()}, **{log: (here.sh("wevtutil", "qe", log, "/c:60", "/rd:true", "/f:text").stdout or "").splitlines() for log in ("Application", "System")})
        return f"the test Chrome didn't open in 20 s. It {'is' if runs else 'is not'} running, it asked for {[a for _, a in self.asked] or 'nothing'}, and in front was: {front}"
    def close(self):
        self.server.shutdown(); chrome_down(self.profile); time.sleep(1); shutil.rmtree(self.profile, ignore_errors=True)
