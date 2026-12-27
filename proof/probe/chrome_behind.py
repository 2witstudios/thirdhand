"""Temporary: does a new Chrome come forward, by how it is started? Five times each."""
import http.server, pathlib, shutil, sys, tempfile, threading, time
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "bench"))
import here
from here import Watch, sh
seen = []
class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self): seen.append((self.path, time.time())); b = b"<title>Behind</title>there<script>requestAnimationFrame(() => fetch('/shown'))</script>"; self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
server = here.Pages(("127.0.0.1", 0), Page); threading.Thread(target=server.serve_forever, daemon=True).start(); url = f"http://127.0.0.1:{server.server_port}/"
chrome = "/Applications/Google Chrome.app"; flags = ["--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync"]
def as_now(p): sh("open", "-g", "-n", "-a", chrome, "--args", f"--user-data-dir={p}", *flags, url)
def no_window_first(p): sh("open", "-g", "-n", "-a", chrome, "--args", f"--user-data-dir={p}", *flags, "--no-startup-window"); time.sleep(1); as_now(p)
def hidden(p): sh("open", "-g", "-j", "-n", "-a", chrome, "--args", f"--user-data-dir={p}", *flags, url)
def as_event(p): sh("open", "-g", "-n", "-a", chrome, url, "--args", f"--user-data-dir={p}", *flags)
for way in (as_now, no_window_first, hidden, as_event):
    for _ in range(5):
        p = tempfile.mkdtemp(prefix="proof-"); seen.clear(); before = here.front_app()
        with Watch() as w:
            began = time.time(); way(p); end = began + 8
            while not any(s[0] == "/shown" for s in seen) and time.time() < end: time.sleep(.02)
            shown = next((round(t - began, 2) for s, t in seen if s == "/shown"), None); time.sleep(1); came = [(round(t - began, 2), a.split("/")[-1]) for t, a in list(w.moves) if t > began and a != before]
        print(way.__name__, "page drawn after", shown, "s; came forward:", came, flush=True); sh("pkill", "-f", p); time.sleep(.7); shutil.rmtree(p, ignore_errors=True)
