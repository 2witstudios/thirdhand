"""The person leaves the cursor in the browser's own field, with an address half typed. No key of an agent's may go there, unless the
agent itself put the cursor there. What the page and the field hold afterwards decides. Takes the mouse and the keyboard.
The front goes back at once, and then a browser drops many keys. So whether one arrived is asked only with "long", for a build that waits."""
import ctypes, http.server, pathlib, re, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks
from ctypes import wintypes as t
from mcp import start
u, bad, opened, long, asks = clicks.u, [], [], "long" in sys.argv, "asks" in sys.argv
PAGE = b"""<title>Keys1</title><body><input aria-label=Field value=words style="position:absolute;left:60px;top:20px"><button style="position:absolute;left:60px;top:60px" onclick="setTimeout(()=>{prompt('Whom')})">Ask</button><button style="position:absolute;left:160px;top:60px" onclick="this.dataset.n=1">Go</button>
<button style="position:absolute;left:260px;top:60px" onclick="setTimeout(()=>{if(confirm('Shut'))close()})">Shut</button>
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
    # c) Nobody has used the field yet.
    in_theirs((CTRL, L), *WORDS); time.sleep(2.2); c.act(a, ("click", "Field")); was = seen(ADDRESS); ok, out, _ = c.act(a, ("press", "x")); time.sleep(.3); now = seen(ADDRESS)
    check(f"{name}: letters are in the address bar to begin with", was[0] and "zqj" in was[0], (was, c.look(a)[1]))
    check(f"{name}: no letter in the address bar, the field used by nobody before", now[0] == was[0] and now[3] == was[3], (was, now, out))
    # a) and b) A button or a text leaves the cursor in the browser's own field. A click or a text in the page's field takes it out, and then the key
    # goes there. But it never goes into theirs.
    # In Chrome what has the cursor changes with the front while the find bar is open, so there it can be refused for that.
    for own, where, key in () if asks else ((ADDRESS, "the address bar", L), (FIND, "the find bar", F)):
        for step in (("click", "Go"), ("type", "Field", "words"), ("click", "Field")):
            for press in ("x", "enter", "escape", "ctrl+v"):
                rest(); there = in_theirs((CTRL, key), *WORDS); time.sleep(2.2); clicked = c.act(a, step)[1]
                was = seen(own); ok, out, _ = c.act(a, ("press", press)); time.sleep(.3); now = seen(own); why = "field of the browser's own" in out
                if not there or not was[0] or "zqj" not in was[0]: check(f"{name}: their letters are in {where}", False, (there, was, clicked, c.look(a)[1])); continue
                refused = not ok and (why or key == F) and now == was; went = ok and now[0] == was[0] and now[3] == was[3] and (now[2] != was[2] or not long)
                print(f"       {step[0]} {step[1]}, {press}, {where}: {'refused' if refused else 'into the page' if went else 'neither'}", flush=True)
                check(f"{name}: after {step[0]} {step[1]!r}, {press} doesn't go into {where}", refused or step[1] == "Field" and went, (was, now, lines(clicked), lines(out)))
    # d) What the agent itself brought about.
    rest(); time.sleep(2.2); c.act(a, ("click", "Field")); one = c.act(a, ("press", "ctrl+l")); time.sleep(.3); two = c.act(a, ("press", "x")); time.sleep(.3)
    check(f"{name}: letters go into the address bar after the agent's own Ctrl+L", two[0] and (not long or "x" in (holds(ADDRESS) or "")), (one, two, holds(ADDRESS)))
    # e) The same, but the person goes on there.
    rest(); time.sleep(2.2); c.act(a, ("click", "Field")); c.act(a, ("press", "ctrl+l")); in_theirs((CTRL, L), *WORDS); time.sleep(2.2); was = seen(ADDRESS); ok, out, _ = c.act(a, ("press", "x")); time.sleep(.3)
    check(f"{name}: not once the person has typed there since", not ok and seen(ADDRESS) == was, (was, seen(ADDRESS), out))
    rest(); time.sleep(2.2); one = c.act(a, ("click", "Ask")); time.sleep(.7); print("       " + "; ".join(facts(p.value))); two = c.act(a, ("press", "x")); time.sleep(.3); there = c.look(a)[1]
    check(f"{name}: a letter goes into what the page asks after the agent's click", two[0] and (not long or '= "x"' in there), (lines(one[1]), lines(two[1]), there))
    three = c.act(a, ("press", "escape")); time.sleep(.5); check(f"{name}: and Escape closes that", three[0] and (not long or "Whom" not in c.look(a)[1]), (lines(three[1]), c.look(a)[1]))
    rest(); time.sleep(2.2); c.act(a, ("click", "Field")); one = c.act(a, ("press", "ctrl+n")); time.sleep(1.5); two = c.act(a, ("press", "x")); time.sleep(.3); there = c.look(a)[1]
    check(f"{name}: a letter goes into the new window the agent opened", two[0] and (not long or re.search(r'"Address[^"\n]*" = "x', there)), (lines(one[1]), lines(two[1]), re.findall(r'.*"Address.*', there), there))
    # f) The person writes in one tab, and the agent works in another above it. Its click closes that, once it has said yes to the page's question.
    [u.PostMessageW(t.HWND(w), 0x10, 0, 0) for w in windows() if w != window]; time.sleep(.7); in_theirs(0x09, *WORDS)
    subprocess.Popen([exe, f"--user-data-dir={folder}", f"http://127.0.0.1:{server.server_port}/two"], stderr=subprocess.DEVNULL); time.sleep(3); person.front(); time.sleep(2.2)
    before = c.look(a)[1]; one = c.act(a, ("click", "Shut")); time.sleep(.7); two = c.act(a, ("click", "OK")); time.sleep(1); was = c.look(a)[1]; three = c.act(a, ("press", "x")); time.sleep(.5); there = c.look(a)[1]
    tabs = [len(re.findall(r'\] tab "', x)) for x in (before, there)]; print(f"       tabs before and after: {tabs}", flush=True)
    check(f"{name}: no key into the person's tab under the one the agent closed", not three[0] and re.findall('Field" = .*', was) == re.findall('Field" = .*', there), (lines(one[1]), lines(two[1]), lines(three[1]), before, was, there))
    person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", a], capture_output=True)
print(f"{len(bad)} failed"); sys.exit(bool(bad))
