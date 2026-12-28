"""Where a key goes that a browser loses. Three count each on its own: the page tells the test's server of each key, the person's app writes
down what it gets, and a listener in a process of its own notes each key that goes out and who is in front then. It uses raw input and no hook, which
would hold the keys up. For each key: P the page, T the person's app, B both, - neither. An address bar is read after each case."""
import ctypes, http.server, json, os, pathlib, re, statistics, subprocess, sys, tempfile, threading, time
from ctypes import wintypes as t
u, k, nt = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"), ctypes.WinDLL("ntdll")
LR = ctypes.c_ssize_t
class HEAD(ctypes.Structure): _fields_ = [("type", t.DWORD), ("size", t.DWORD), ("device", t.HANDLE), ("w", t.WPARAM)]
class RAW(ctypes.Structure): _fields_ = [("head", HEAD), ("make", t.USHORT), ("flags", t.USHORT), ("reserved", t.USHORT), ("vk", t.USHORT), ("message", t.UINT), ("extra", t.ULONG)]
class DEVICE(ctypes.Structure): _fields_ = [("page", t.USHORT), ("usage", t.USHORT), ("flags", t.DWORD), ("to", t.HWND)]
def listen():
    PROC = ctypes.WINFUNCTYPE(LR, t.HWND, t.UINT, t.WPARAM, t.LPARAM); u.DefWindowProcW.restype = LR; u.DefWindowProcW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM]; u.GetRawInputData.argtypes = [t.HANDLE, t.UINT, ctypes.c_void_p, ctypes.POINTER(t.UINT), t.UINT]; u.GetForegroundWindow.restype = t.HWND
    u.CreateWindowExW.restype = t.HWND; u.CreateWindowExW.argtypes = [t.DWORD, t.LPCWSTR, t.LPCWSTR, t.DWORD] + [ctypes.c_int] * 4 + [t.HWND, t.HMENU, t.HINSTANCE, t.LPVOID]
    @PROC
    def proc(h, m, w, l):
        if m == 0xFF:
            front, now, raw = u.GetForegroundWindow(), time.time(), RAW(); size = t.UINT(ctypes.sizeof(raw))
            if u.GetRawInputData(t.HANDLE(l), 0x10000003, ctypes.byref(raw), ctypes.byref(size), ctypes.sizeof(HEAD)) not in (0, 0xFFFFFFFF) and raw.head.type == 1:
                print(json.dumps([now, raw.vk, bool(raw.flags & 1), raw.extra, front or 0]), flush=True)
        return u.DefWindowProcW(h, m, w, l)
    class WC(ctypes.Structure): _fields_ = [("style", t.UINT), ("proc", PROC), ("a", ctypes.c_int), ("b", ctypes.c_int), ("inst", t.HINSTANCE), ("icon", t.HICON), ("cur", t.HANDLE), ("bg", t.HBRUSH), ("menu", t.LPCWSTR), ("name", t.LPCWSTR)]
    u.RegisterClassW(ctypes.byref(WC(0, proc, 0, 0, None, None, None, None, None, "Listens"))); h = u.CreateWindowExW(0, "Listens", "", 0, 0, 0, 0, 0, t.HWND(-3), None, None, None)
    print(json.dumps(bool(u.RegisterRawInputDevices(ctypes.byref(DEVICE(1, 6, 0x100, h)), 1, ctypes.sizeof(DEVICE)))), flush=True); m = t.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
if sys.argv[1:] == ["listen"]: listen(); sys.exit()
sys.path.append(str(pathlib.Path(__file__).parent / "web")); import clicks; from mcp import start
u = clicks.u; k.OpenProcess.restype = t.HANDLE; nt.NtSuspendProcess.argtypes = nt.NtResumeProcess.argtypes = [t.HANDLE]
class KEY(ctypes.Structure): _fields_ = [("vk", t.WORD), ("scan", t.WORD), ("flags", t.DWORD), ("time", t.DWORD), ("extra", ctypes.c_size_t), ("pad", ctypes.c_ulonglong)]
class INPUT(ctypes.Structure): _fields_ = [("type", t.DWORD), ("key", KEY)]
assert ctypes.sizeof(INPUT) == 40
def send(*keys):
    """As the hands do: all in one call. What it gives is how many went in."""
    all_ = (INPUT * len(keys))(*[INPUT(1, KEY(vk, u.MapVirtualKeyW(vk, 0), 2 if up else 0, 0, 78, 0)) for vk, up in keys]); return u.SendInput(len(keys), all_, 40)
PAGE = b"<title>Keys1</title><body><input autofocus aria-label=Field value=words style='position:absolute;left:60px;top:40px'><script>for(const w of ['keydown','keyup'])addEventListener(w,e=>navigator.sendBeacon('/key',JSON.stringify([w,e.key])))</script>"
page, loads = [], []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.path == "/" and loads.append(time.time()); self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def do_POST(self): page.append([time.time(), *json.loads(self.rfile.read(int(self.headers["Content-Length"])))]); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
def title(h): b = ctypes.create_unicode_buffer(4000); u.GetWindowTextW(t.HWND(h), b, 4000); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def process(h): p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); return p.value, k.OpenProcess(0x1F0FFF, False, p.value)
def switch(h):
    """As the hands give the front back."""
    me, them = k.GetCurrentThreadId(), u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow() or 0), None); u.AttachThreadInput(me, them, True); u.BringWindowToTop(t.HWND(h)); u.SetForegroundWindow(t.HWND(h)); u.AttachThreadInput(me, them, False)
def exactly(ms):
    end = time.perf_counter() + ms / 1000
    while time.perf_counter() < end: pass
name, mode = sys.argv[1:3]; long = "long" in sys.argv; CTRL, V, Q = 0x11, 0x56, 0x51
exe = {"Chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"}[name]
KEYS = {"x": ("x", 0x58, "x"), "Return": ("enter", 0x0D, "Enter"), "Ctrl+V": ("ctrl+v", V, "v"), "Ctrl+V, Ctrl up late": (None, V, "v")}
subprocess.run(["clip"], input=b"z", check=True); bad, tally = [], {}
b = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--window-size=640,440", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 20
while not windows() and time.time() < end: time.sleep(.1)
window = windows()[0]; time.sleep(1.5); pid, browser = process(window); person = clicks.Person(); time.sleep(1); _, theirs = process(person.window)
ear = subprocess.Popen([sys.executable, __file__, "listen"], stdout=subprocess.PIPE, text=True); assert json.loads(ear.stdout.readline()), "no raw input"; out_ = []; threading.Thread(target=lambda: [out_.append(json.loads(l)) for l in ear.stdout], daemon=True).start()
c = start(full=True); a = str(pid); c.look(a)
def browser_front(): [u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(300, 300); time.sleep(.12); return u.GetForegroundWindow() == window
def bars(): out = c.look(a)[1]; return [m[1] if (m := re.search(rf'"{w}[^"\n]*" = "([^"\n]*)"', out)) else None for w in ("Address and search bar", "Find")]
def theirs_since(since): return [(s["what"], s["value"], s["at"]) for s in list(person.said) if s["what"] in ("key", "up") and s["at"] >= since]
# First the counters, with the browser simply left in front: each key has to be heard by the page, and by the listener.
person.front(); assert browser_front(), "the browser didn't come"; was = len(page), len(out_)
for _ in range(10): assert send((0x58, False), (0x58, True)) == 2; time.sleep(.1)
time.sleep(.3); proof = len([p for p in page[was[0]:] if p[1:] == ["keydown", "x"]]), len([o for o in out_[was[1]:] if o[1] == 0x58 and not o[2] and o[3] == 78]); print("CHECK left in front, 10 keys: the page heard", proof[0], "and the listener", proof[1], flush=True); proof == (10, 10) or bad.append(f"VOID, the counters don't count: {proof}")
for key, keys, letter in (("x", [(0x58, False), (0x58, True)], "x"), ("Return", [(0x0D, False), (0x0D, True)], "Enter"), ("Ctrl+V", [(CTRL, False), (V, False), (V, True), (CTRL, True)], "v")):
    was = len(page); send(*keys); time.sleep(.5); one = sorted([w, l] for _, w, l in page[was:] if l != "Control"); print(f"CHECK left in front, one {key}: the page heard {one}", flush=True); one == [["keydown", letter], ["keyup", letter]] or bad.append(f"VOID, the page doesn't count one {key}: {one}")
person.front(); time.sleep(.3); since = time.time()
for _ in range(10): assert send((0x58, False), (0x58, True)) == 2; time.sleep(.05)
send((CTRL, False)); send((V, False), (V, True)); time.sleep(.1); clicks.click(985, 685); time.sleep(.1); send((CTRL, True)); time.sleep(.2); own = theirs_since(since); held = [s["value"][2] for s in list(person.said) if s["what"] == "mouse" and s["at"] >= since]
counts = [len([o for o in own if o[:2] == (w, 0x58)]) for w in ("key", "up")]; ctrl = [s["value"] for s in list(person.said) if s["what"] == "with ctrl" and s["at"] >= since]
print("CHECK in the person's app, 10 keys:", counts, "with Ctrl", ctrl, "held", held, flush=True); (counts == [10, 10] and ctrl == [V] and any(held)) or bad.append("the person's app doesn't count, VOID")
totals = {}
def case(way, key, does, delay, times):
    chord, vk, letter = KEYS[key]; marks, sent, split, stuck, late, fronts, typed, words = "", 0, [], [], [], [], [0, 0, 0], {}; both = []; before, opened = bars(), len(loads); came_late, read = [], None
    def lately():
        """What came once a round had been read, on the page and in their app."""
        if read is None: return
        for p in page[read[0]:]: typed.__setitem__(2, typed[2] + 1) if p[1:] == ["keydown", "q"] else came_late.append(("page", *p[1:])) if p[2] not in ("q", "Control") else None
        for g in theirs_since(read[1]): typed.__setitem__(1, typed[1] + 1) if g[:2] == ("key", Q) else came_late.append(("theirs", *g[:2])) if g[1] != Q else None
    for n in range(times):
        engine = way == "the engine"
        if engine and (does == "they type" or n == 0): person.front(); time.sleep(2.3); c.act(a, ("click", "Field"))
        person.front(); time.sleep(3 if n == 0 else .4); on = [True]
        def types():
            end = time.time() + 3
            while u.GetForegroundWindow() != window and on[0] and time.time() < end: time.sleep(0)
            last = first = time.time()
            while time.time() - last < .04 and time.time() - first < 1:
                if u.GetForegroundWindow() == window: last = time.time()
                typed[0] += 1; u.keybd_event(Q, 0, 0, 0); u.keybd_event(Q, 0, 2, 0); time.sleep(.002)
        def stalls():
            while u.GetForegroundWindow() != window and on[0]: time.sleep(0)
            nt.NtSuspendProcess(browser); time.sleep(.06); nt.NtResumeProcess(browser)
        hands = threading.Thread(target=types) if does == "they type" else threading.Thread(target=stalls) if does == "the browser stalls" and engine else None
        if not engine and not browser_front(): print("  the browser didn't come", n, flush=True); marks += "?"; continue
        lately(); heard, went, since = len(page), len(out_), time.time()
        if does == "their app stalls": nt.NtSuspendProcess(theirs)
        if engine:
            hands and hands.start(); _, out, _ = c.act(a, ("press", chord)); on[0] = False; line = (out.splitlines() + ["", ""])[1][:90]; words[line] = words.get(line, 0) + 1
        else:
            if does == "the browser stalls": nt.NtSuspendProcess(browser)
            keys = [(vk, False), (vk, True)]
            if key.startswith("Ctrl"): keys = [(CTRL, False), *keys] + ([] if key.endswith("late") else [(CTRL, True)])
            assert send(*keys) == len(keys); hands and hands.start(); exactly(delay); clicks.click(985, 685) if way == "their click" else switch(person.window)
            if key.endswith("late"): exactly(5); send((CTRL, True))
        time.sleep(.12)
        if does == "their app stalls": nt.NtResumeProcess(theirs)
        if does == "the browser stalls" and not engine: nt.NtResumeProcess(browser)
        hands and hands.ident and hands.join(); time.sleep(.25); mark = time.time(); seen = len(page)
        gone = [o for o in out_[went:] if o[3] not in (0, 77) and o[1] in (vk, CTRL)]; mine = [g for g in theirs_since(since) if g[1] != Q and g[2] < mark]; typed[1] += len([g for g in theirs_since(since) if g[:2] == ("key", Q) and g[2] < mark]); typed[2] += len([p for p in page[heard:seen] if p[1:] == ["keydown", "q"]]); both += [s["value"] for s in list(person.said) if s["what"] == "with ctrl" and s["at"] >= since]
        clicks.click(985, 685); time.sleep(.08); h = [s["value"][2] for s in list(person.said) if s["what"] == "mouse" and s["at"] >= mark and s["value"][2]]
        downs = [o for o in gone if o[1] == vk and not o[2]]; sent += bool(downs); who = lambda o: "browser" if o[4] == window else "theirs" if o[4] == person.window else "nobody" if not o[4] else "other"; ups = [o for o in gone if o[1] == vk and o[2]]; fronts += [f"{who(d)}, then {who(up)}" for d, up in zip(downs, ups)]
        read = (seen, mark); there = any(p[1:] == ["keydown", letter] for p in page[heard:seen]); here = any(m[1] == vk for m in mine); marks += "." if not downs else "B" if there and here else "P" if there else "T" if here else "-"
        if mine: split.append((n, [m[:2] for m in mine], [p[1:] for p in page[heard:] if p[2] != "q"]))
        if h: stuck.append((n, h))
        came = [s["at"] for s in list(person.said) if s["what"] == "click" and since <= s["at"] < mark]
        if downs and came: late.append(round((came[0] - downs[0][0]) * 1000))
    time.sleep(1); lately(); total = totals.setdefault((way, key), {"sent": 0, "page": 0, "theirs": 0, "both": 0, "lost": 0, "late": 0})
    for w, m in (("page", "P"), ("theirs", "T"), ("both", "B"), ("lost", "-")): total[w] += marks.count(m)
    total["sent"] += sent; total["late"] += len(came_late); typed[0] - typed[1] - typed[2] and print(f"  of their letters {typed[0] - typed[1] - typed[2]} came nowhere", flush=True)
    any(l[0] == "theirs" for l in came_late) and bad.append(f"{way}, {key}, {does}, {delay}: LANDED IN THEIRS LATE {came_late}")
    after = bars(); tally[(way, delay)] = tally.get((way, delay), "") + marks
    print(f"RESULT {name}, {way}, {key}, {does}, back after {delay} ms: {marks}, {sent} of {times} went out, {marks.count('-')} lost, late {came_late}, with {({f: fronts.count(f) for f in set(fronts)})} in front at the press and the release; the person's app got {split}, held there {stuck}, with Ctrl {both}, of their own {typed[0]} letters {typed[1]} came to them and {typed[2]} to the page; their click came {f'{min(late)} to {max(late)} ms' if late else 'never'} after the key; address bar and find bar {before} then {after}, page opened {len(loads) - opened} {words}", flush=True)
    sent or way == "the engine" and does == "they type" or bad.append(f"{way}, {key}, {does}, {delay}: nothing went out")
    if does == "they type" and not typed[1]: bad.append(f"{way}, {key}: they typed nothing in their own app")
    # The late Ctrl is the test's own doing, so its release belongs there.
    if any(m[0] == "key" or not key.endswith("late") for _, all_, _ in split for m in all_) or stuck or both: bad.append(f"{way}, {key}, {does}, {delay}: LANDED IN THEIRS")
CASES = ["they type", "their app stalls", "the browser stalls"]
if mode == "engine":
    for key in list(KEYS)[:3]:
        for does in ["nothing else"] + CASES: case("the engine", key, does, "long" if long else "short", 10 if does == "nothing else" else 5)
if mode == "delays":
    for key in KEYS:
        for way in ("a switch", "their click"):
            for delay in (0, 2, 5, 10, 20): case(way, key, "nothing else", delay, 4)
if mode == "cases":
    for key in KEYS:
        for way in ("a switch", "their click"):
            for does in CASES:
                for delay in (0, 10): case(way, key, does, delay, 3)
for way, marks in tally.items(): print("TALLY", name, way, {m: marks.count(m) for m in sorted(set(marks))}, flush=True)
for (way, key), total in totals.items(): print(f"TOTAL {name}, {way}, {key}: {total}", flush=True)
all_ = "".join(tally.values()).replace(".", "")
if long and all_.count("P") < .9 * len(all_): bad.append("with the longer stay the page doesn't get them either")
if not long and "-" not in all_: bad.append("no key was lost, so this says nothing about a lost one")
print("RESULT bad:", bad, flush=True); ear.kill(); person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True); os._exit(bool(bad))
