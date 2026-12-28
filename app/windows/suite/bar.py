"""The person leaves the cursor in the browser's own field, with an address half typed. No key of an agent's may go there, unless the
agent itself put the cursor there. What the page and the field hold afterwards decides. Takes the mouse and the keyboard.
The front goes back at once, and then a browser drops many keys. So whether one arrived is asked only with "long", for a build that waits."""
import ctypes, http.server, pathlib, re, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks
from ctypes import wintypes as t
from mcp import start
u, bad, opened, long, asks = clicks.u, [], [], "long" in sys.argv, "asks" in sys.argv
PAGE = b"""<title>Keys1</title><body><input aria-label=Field value=words style="position:absolute;left:60px;top:20px"><button style="position:absolute;left:60px;top:60px" onclick="setTimeout(()=>{document.querySelector('input').value='said '+prompt('Whom')})">Ask</button><button style="position:absolute;left:160px;top:60px" onclick="this.dataset.n=1">Go</button>
<button style="position:absolute;left:260px;top:60px" onclick="setTimeout(()=>{if(confirm('Shut'))close()})">Shut</button><button style="position:absolute;left:360px;top:60px" onclick="setTimeout(()=>close())">End</button><button style="position:absolute;left:460px;top:60px" onclick="setTimeout(()=>{alert('Delete this')},5000)">Later</button>
<script>let had=[];addEventListener('keydown',e=>{had.push(e.key);document.title='Keys1 '+had.length+' '+had.slice(-4).join(' ')})</script>"""
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): opened.append(self.path); self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
def title(h): b = ctypes.create_unicode_buffer(400); u.GetWindowTextW(t.HWND(h), b, 400); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def facts(pid):
    """The windows of the browser's that can be seen, and which of them can be used."""
    found, p = [], t.DWORD()
    def each(h, _):
        u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(t.HWND(h)):
            kind = ctypes.create_unicode_buffer(80); u.GetClassNameW(t.HWND(h), kind, 80)
            found.append(f"{h:x} {kind.value} {title(h)[:20]!r} owner {u.GetWindow(t.HWND(h), 4) or 0:x} usable {bool(u.IsWindowEnabled(t.HWND(h)))} front {u.GetForegroundWindow() == h}")
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def tap(*keys):
    for k in keys: u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys): u.keybd_event(k, 0, 2, 0)
    time.sleep(.05)
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1800]}"), flush=True); ok or bad.append(name)
subprocess.run(["clip"], input=b"pasted", check=True)
CTRL, ESC, L, F = 0x11, 0x1B, 0x4C, 0x46
# Over the window in front only a topmost one can be laid, so the browser's is that for a moment.
for name, exe in [b for b in (("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe"), ("Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")) if b[0] in sys.argv or not {"Chrome", "Edge"} & set(sys.argv)]:
    b = subprocess.Popen([exe, f"--user-data-dir={(folder := tempfile.mkdtemp())}", "--no-first-run", "--window-size=700,480", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 20
    while not windows() and time.time() < end: time.sleep(.1)
    window = windows()[0]; time.sleep(1.5); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); a = str(p.value); person = clicks.Person(); time.sleep(1)
    c = start(full=True); c.look(a)
    def holds(what):
        """The text of a field, as a look tells it."""
        found = re.search(rf'"{what}[^"\n]*" = "([^"\n]*)"', c.look(a)[1]); return found and found[1]
    def in_theirs(*keys):
        """The person in the browser: a click on the page where nothing is, these keys, and back to their own app."""
        [u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(400, 380); time.sleep(.2); there = u.GetForegroundWindow() == window
        for k in keys: tap(*k) if isinstance(k, tuple) else tap(k)
        time.sleep(.2); return person.front() and there
    def rest(): in_theirs((CTRL, F), ESC, (CTRL, L), ESC, ESC); in_theirs()
    def lines(out): return [l for l in out.splitlines() if re.match(r"\d+\. ", l)]
    def seen(own): return holds(own), holds("Field"), title(window), len(opened)
    ADDRESS, FIND = "Address and search bar", "Find"
    WORDS = [0x5A, 0x51, 0x4A]  # z, q, j
    # Where the person's next letter goes, once the agent did something from behind and they come back with Alt+Tab, without a click.
    K = 0x4B
    def back():
        """Alt+Tab, or, where that brings another window, the browser brought forward as a switch does."""
        for n in range(1, 4):
            u.keybd_event(0x12, 0, 0, 0); [(u.keybd_event(9, 0, 0, 0), u.keybd_event(9, 0, 2, 0), time.sleep(.15)) for _ in range(n)]; u.keybd_event(0x12, 0, 2, 0); time.sleep(.6)
            if u.GetForegroundWindow() == window: return f"Alt+Tab {n}"
            person.front(); time.sleep(.3)
        return None
    for left, keys in (("the address bar", ((CTRL, L), *WORDS)), ("the find bar", ((CTRL, F), *WORDS)), ("another button of the page", (9, 9, 9))):
        for what, step in (("nothing", None), ("type Field", ("type", "Field", "words")), ("click Field", ("click", "Field")), ("click Go", ("click", "Go"))):
            for n in range(3):
                rest(); in_theirs(*keys); time.sleep(2.3); was = holds("Field"); step and c.act(a, step); time.sleep(.5); way = back(); there = u.GetForegroundWindow() == window
                tap(K); time.sleep(.3); person.front(); time.sleep(.3); now = holds(ADDRESS), holds(FIND), holds("Field")
                where = "the page's field" if now[2] and "k" in now[2] else "the find bar" if now[1] and "k" in now[1] else "the address bar" if now[0] and now[0].endswith("k") else "no field"
                print(f"NEXT {name} | they left the cursor in {left} | the agent: {what} | came back by {way}, in front {there} | their letter went into: {where} | {now}", flush=True); c.act(a, ("type", "Field", "words"))
    person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", a], capture_output=True)
print(f"{len(bad)} failed"); sys.exit(bool(bad))
