"""A Chrome started a moment ago: the first look at its window has the page, and one whose page can't be read says so.
usage: fresh.py [how many starts]"""
import http.server, pathlib, shutil, sys, tempfile, threading, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
from mcp import *; from here import WINDOWS, Pages, chrome_down, chrome_up, keep
TIMES = next((int(a) for a in sys.argv[1:] if a.isdigit()), 2); LATE = 14; UNREADY = "The page isn't readable yet"
PAGE = b"<!doctype html><meta charset=utf-8><title>Fresh</title><h1>A page</h1><label>Name <input></label><button>Save</button>"
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        if self.path == "/late": time.sleep(LATE)
        if self.path == "/never": time.sleep(300)
        page = b"" if self.path == "/empty" else PAGE
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Content-Length", str(len(page))); self.end_headers(); self.wfile.write(page)
server = Pages(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or (bad.append(name), keep(name))
class Fresh:
    """A new Chrome with a profile of its own, `after` seconds from its start."""
    def __init__(self, after, path="", *more): self.after, self.path, self.more = after, path, more
    def __enter__(self):
        self.profile = tempfile.mkdtemp(prefix="fresh-"); self.pid, self.back = chrome_up(self.profile, f"http://127.0.0.1:{server.server_port}/{self.path}", *self.more); self.born = time.time()
        while True:
            try: self.name = str(self.pid()); break
            except StopIteration:
                if time.time() > self.born + 30: raise
                time.sleep(.02)
        time.sleep(self.after); return self
    def __exit__(self, *_): self.back(); chrome_down(self.profile); time.sleep(.6); shutil.rmtree(self.profile, ignore_errors=True)
    def look(self):
        """The first look that shows a window. Until Chrome has one there is nothing to be wrong about."""
        while True:
            ok, out, ms = c.look(self.name)
            if "<window" in out or time.time() > self.born + 60: return out, ms
            time.sleep(.1)
start(refuse_all=True); c = Client(); whole = lambda out: 'button "Save"' in out and 'textfield "Name"' in out
try:
    for n in range(TIMES):
        after = [0, .2, .5, 1, 2][n % 5]
        with Fresh(after) as f: out, ms = f.look(); check(f"start {n + 1}, looked at after {after} s: the first look has the page ({ms} ms, {time.time() - f.born:.1f} s from the start)", whole(out) and UNREADY not in out, out)
    with Fresh(0, "late") as f:
        out, ms = f.look(); check(f"a page that comes after {LATE} s: until then the answer says so ({ms} ms)", UNREADY in out and not whole(out), out)
        while UNREADY in out and time.time() < f.born + 40: out, ms = c.look(f.name)[1:]
        check(f"and then it is there ({time.time() - f.born:.1f} s from the start)", whole(out), out)
    # On the Mac also a Chrome that has the page and doesn't tell it. On Windows it tells it with this switch too.
    for what, *how in [("a page that never comes", "never"), ("an empty page", "empty")] + [("a page that Chrome never tells", "", "--disable-renderer-accessibility")] * (not WINDOWS):
        with Fresh(0, *how) as f:
            out, ms = f.look(); check(f"{what}: the answer says so ({ms} ms)", UNREADY in out and not whole(out), out)
            ok, out, ms = c.look(f.name); check(f"every time, and within about a second ({ms} ms)", UNREADY in out and ms < 1500, out)
            ok, out, ms = c.look(f.name, filter="no such words"); check("also when nothing matches a filter", UNREADY in out, out)
            ok, out, ms = c.act(f.name, ("click", "Save")); check("also when a step finds nothing", not ok and UNREADY in out, out)
finally: start()
print(f"{len(bad)} failed"); sys.exit(bool(bad))
