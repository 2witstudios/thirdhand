"""Keys counted. With the browser in front, where a key can be sent to a page at all: a hundred each of x, Return, Ctrl+V, Escape and the arrows, and the page
says which it heard. Then with the person typing in another app: each key is refused, and every letter of theirs arrives with them, once and in order, and none
in the page. usage: hundred.py Chrome|Edge [TRIES]. Takes the mouse and the keyboard."""
import collections, ctypes, http.server, os, statistics, subprocess, sys, tempfile, threading, time
import clicks, here, mcp
from ctypes import wintypes as t
if "CI" not in os.environ: sys.exit("this takes the front, the mouse and the keyboard. Run it in CI")
u, name, TRIES, bad, page = clicks.u, sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 100, [], []
EXE = {"Chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"}[name]
# "Deaf": from then on the page keeps every fifth key to itself, so that the count is seen to notice one that doesn't come.
PAGE = b"""<title>Keys1</title><body><input aria-label=Field value=words style="position:absolute;left:60px;top:20px"><button style="position:absolute;left:60px;top:80px" onclick="n=0;deaf=!deaf">Deaf</button>
<script>let deaf=false,n=0;addEventListener('keydown',e=>{if(['Control','Shift','Alt'].includes(e.key))return;if(deaf&&++n%5==0)return;navigator.sendBeacon('/key',(e.ctrlKey?'ctrl+':'')+e.key+' '+document.activeElement.tagName)})</script>"""
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def do_POST(self): page.append((time.time(), self.rfile.read(int(self.headers["Content-Length"])).decode())); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
def title(h): b = ctypes.create_unicode_buffer(400); u.GetWindowTextW(t.HWND(h), b, 400); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def check(ok, what): print("ok    " if ok else "FAILED", what, flush=True); ok or bad.append(what)
def until(true, seconds):
    end = time.time() + seconds
    while not true() and time.time() < end: time.sleep(.005)
    return true()
subprocess.run(["clip"], input=b"z", check=True)
server = here.Pages(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
b = subprocess.Popen([EXE, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--window-size=700,480", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL)
if not until(windows, 40): sys.exit("the browser didn't open: this shows nothing")
window = windows()[0]; time.sleep(2); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); app = str(p.value); person = clicks.Person(); time.sleep(1); c = mcp.start(full=True); c.look(app)
def in_front():
    """The person goes to the browser, clicks where nothing is, and pauses. Then the agent goes to its field."""
    [u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(400, 380); time.sleep(2.6); ok, out, _ = c.act(app, ("click", "Field")); time.sleep(.3)
    return ok and u.GetForegroundWindow() == window or print("       it didn't come in front, or the field wasn't clicked:", " ".join(out.split())[:400], flush=True)
KEYS = {"x": ["x"], "return": ["Enter"], "ctrl+v": ["ctrl+v"], "escape": ["Escape"], "arrows": ["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"]}
SAYS = {"ArrowDown": "down", "ArrowUp": "up", "ArrowLeft": "left", "ArrowRight": "right"}
def count(key, tries):
    """How many of the tries the page heard, each exactly once and as that key, in its field."""
    arrived, times, front, again = 0, [], 0, 0
    for n in range(tries):
        if u.GetForegroundWindow() != window: again += 1; in_front()
        letter = KEYS[key][n % len(KEYS[key])]; had, began = len(page), time.perf_counter(); ok, out, ms = c.act(app, ("press", SAYS.get(letter, key))); until(lambda: len(page) > had, 1); time.sleep(.03); got = [k for _, k in page[had:]]
        times.append(ms); fine = got == [letter + " INPUT"]; arrived += fine
        if not fine: print(f"       {key}, try {n}: the page heard {got or 'nothing'}; in front {u.GetForegroundWindow() == window}; the agent was told: {' '.join(out.split())[:500]}", flush=True)
    return arrived, round(statistics.median(times)), max(times), again
if not in_front() and not in_front(): sys.exit("the browser didn't stay in front: this shows nothing")
c.act(app, ("click", "Deaf"), ("click", "Field")); time.sleep(.3); got = count("x", 10)[0]; print("planted: a page that keeps every fifth key to itself:", got, "of 10", flush=True); c.act(app, ("click", "Deaf"), ("click", "Field")); time.sleep(.3)
if got != 8: sys.exit("THE COUNT DOESN'T NOTICE A KEY THAT ISN'T HEARD, or loses others: this shows nothing")
for key in KEYS:
    arrived, middle, most, again = count(key, TRIES); check(arrived >= TRIES * .99, f"COUNT {name}, {key}: {arrived} of {TRIES} arrived; ms: middle {middle}, most {most}; brought to the front again {again} times")
# The person types in another app, some eleven letters a second and never an x, while the agent works in the page.
class Types(threading.Thread):
    def __init__(self): super().__init__(daemon=True); self.keys, self.on = [], True; self.start()
    def run(self):
        while self.on: key = ord("ABCDEFGHIJKLMNOPQRSTUW"[len(self.keys) % 22]); self.keys.append(key); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0); time.sleep(.06)
if not person.front(): sys.exit("the person's window didn't come in front: this shows nothing")
time.sleep(2.5); mine, had = len(person.said), len(page); types = Types(); said = collections.Counter(); clicked = 0
for key in KEYS:
    for n in range(max(TRIES // 5, 4)):
        clicked += c.act(app, ("click", "Field"))[0]; _, out, _ = c.act(app, ("press", SAYS.get(KEYS[key][n % len(KEYS[key])], key))); no = "lose nearly every one" in out; said["refused" if no else "else"] += 1
        no or print(f"       {key} from behind, try {n}, wasn't refused: {' '.join(out.split())[:500]}", flush=True)
types.on = False; types.join(); time.sleep(1); got = [s["value"] for s in person.said[mine:] if s["what"] == "key"]; heard = [k for _, k in page[had:]]
check(said["else"] == 0 and clicked > 0, f"from behind each key is refused: {dict(said)}; clicks in the field that worked: {clicked}")
check(got == types.keys, f"THEIRS {name}: {len(got)} of {len(types.keys)} letters arrived with the person, {'all in order' if got == types.keys else 'NOT the same ones in order'}")
check(not heard, f"THEIRS {name}: {len(heard)} keys went into the page: {heard[:10]}")
print("bad:", bad, flush=True); mcp.stop(); person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True); os._exit(bool(bad))
