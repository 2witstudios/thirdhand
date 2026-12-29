"""With the display off a click in the browser's own address field needs the front. Whether the browser comes in time, with ours and with main's program in turns. A trial, not for main.

  dark.py chrome|edge ROUNDS [like]    `like`: as the row in undrawn.py does it, without a window over the browser, with one server for all rounds and a step that fails before
  dark.py chrome|edge ROUNDS away      the display stays on and nobody touches anything: ours and main's program at the same pace, for 60 s each, behind a console and behind a window of the
                                       person's. Then the person presses a key, and it goes on for a little"""
from drawing import *
import ctypes, re
u.GetForegroundWindow.restype = H
browser, many, got, late = sys.argv[1], int(sys.argv[2]), collections.defaultdict(collections.Counter), collections.defaultdict(list)
os.environ["THIRDHAND_TRACE"] = "1"; test = Page(browser, "tiny"); ours, main = mcp.FULL, mcp.FULL.with_name("at-full-before.exe"); assert main.exists(); FRONTS, ends = [], []
def watch():
    was = None
    while not ends:
        now = u.GetForegroundWindow()
        if now != was: FRONTS.append((time.perf_counter(), now)); was = now
        time.sleep(.001)
threading.Thread(target=watch, daemon=True).start()
class IDLE(ctypes.Structure): _fields_ = [("size", ctypes.c_uint), ("tick", ctypes.c_uint)]
def touched_ago():
    """How long ago Windows says anything was touched, in seconds, and for how long it keeps apps from coming forward after that."""
    i, lock = IDLE(8, 0), ctypes.c_uint(); u.GetLastInputInfo(ctypes.byref(i)); u.SystemParametersInfoW(0x2000, 0, ctypes.byref(lock), 0)
    return f"touched {((ctypes.windll.kernel32.GetTickCount() - i.tick) & 0xFFFFFFFF) / 1000:.1f} s ago, lock {lock.value} ms"
def step(whose, kind, state):
    """One step that needs the browser in front: its address field, a key into the page, its menu."""
    menu = re.search(r'\[(e\d+)\] (?:menubutton|popup|button)[^\n]*"(?:Chrome|Settings and more[^"]*)"', test.c.look(test.app)[1]) if kind == "menu" else None
    if kind == "menu" and not menu: print("no menu button found", flush=True); return
    what = {"address": ("click", "Address and search bar"), "key": ("press", "right"), "menu": ("click", menu[1] if menu else "")}[kind]
    before, at = u.GetForegroundWindow(), time.perf_counter(); fine, said, ms = test.c.act(test.app, what); time.sleep(.4)
    seen = [f"{(when - at) * 1000:.0f}:{'browser' if w and pid_of(w) == test.w.pid else cls(w) if w else 'nobody'}" for when, w in FRONTS if when > at]
    row = f"{whose}, {kind}, {state}"; got[row]["was in front already" if before and pid_of(before) == test.w.pid else "worked" if fine else "didn't"] += 1; late[row].append(ms)
    print(f"{row}: {fine}, {ms} ms; {touched_ago()}; before it {cls(before) if before else 'nobody'}; {' '.join(seen)}; {said[:230]!r}", flush=True)
    if kind == "menu" and fine: print("   its menu is closed:", test.c.act(test.app, ("press", "escape"))[0], flush=True); time.sleep(.4)
class ENTRY(ctypes.Structure): _fields_ = [("size", t.DWORD), ("usage", t.DWORD), ("thread", t.DWORD), ("owner", t.DWORD), ("a", t.LONG), ("b", t.LONG), ("flags", t.DWORD)]
class GUI(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), ("active", H), ("focus", H), ("capture", H), ("menu", H), ("moves", H), ("caret", H), ("r", t.RECT)]
def whose_window(h):
    """Which program and thread Windows names for a window, and which threads of any program say that it is their active one."""
    k = ctypes.windll.kernel32; k.CreateToolhelp32Snapshot.restype = H; snap, e, found = H(k.CreateToolhelp32Snapshot(4, 0)), ENTRY(ctypes.sizeof(ENTRY)), []; more = k.Thread32First(snap, ctypes.byref(e))
    names = {p: n for n, ps in here.names().items() for p in ps}
    while more:
        g = GUI(ctypes.sizeof(GUI))
        if u.GetGUIThreadInfo(e.thread, ctypes.byref(g)) and g.active == h: found.append((names.get(e.owner, "?"), e.thread))
        more = k.Thread32Next(snap, ctypes.byref(e))
    k.CloseHandle(snap); p = t.DWORD(); named = u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return f"{cls(h)}: Windows names {names.get(p.value, '?')}, thread {named}; active in {found}"
def after():
    """Many first tries after a key of the person's, 5 s and 40 s later, each on a program that has been running a while: ours and main's in turns."""
    for turn in range(2):
        for front in ("a console", "the person's window"):
            for whose, exe in (("ours", ours), ("main", main))[::1 if turn else -1]:
                mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True); until(lambda: "Number" in test.c.look(test.app)[1], 10, .1)
                if front == "a console": person = subprocess.Popen([r"C:\Windows\System32\conhost.exe", "cmd.exe", "/k", "title theirs"], creationflags=0x10); time.sleep(1.5); h = next((w for w in each(u.EnumWindows) if cls(w) == "ConsoleWindowClass" and u.IsWindowVisible(H(w)) and top_at(300, 300) == w), None); print("console:", h, flush=True); h and u.SetWindowPos(H(h), None, 40, 40, 900, 500, 0)
                else: person = test.covers()
                clicks_on(person); print("  ", whose_window(u.GetForegroundWindow() or 0), flush=True)
                for wait in (5, 40, 5, 5, 40, 5, 5):
                    u.keybd_event(0x10, 0, 0, 0); time.sleep(.03); u.keybd_event(0x10, 0, 2, 0); time.sleep(wait); at = len(here.TRACE.read_text("utf8", errors="replace").splitlines()) if here.TRACE.exists() else 0
                    step(f"{whose}, behind {front}", "address", f"{wait} s after a key"); print("\n".join("       " + l[:200] for l in (here.TRACE.read_text("utf8", errors="replace").splitlines()[at:] if here.TRACE.exists() else []) if "front" in l or "JOIN" in l), flush=True)
                person.kill(); person.wait(); time.sleep(.5)
def click(whose, state):
    before, at = u.GetForegroundWindow(), time.perf_counter(); fine, said, ms = test.c.act(test.app, ("click", "Address and search bar")); time.sleep(1.5)
    # Whose window had the front when, up to 1.5 s after the answer.
    seen = [f"{(when - at) * 1000:.0f}:{'browser' if w and pid_of(w) == test.w.pid else cls(w) if w else 'nobody'}" for when, w in FRONTS if when > at]
    row = f"{whose}, display {state}"; got[row]["was in front already" if before and pid_of(before) == test.w.pid else "worked" if fine else "didn't"] += 1; late[row].append(ms)
    print(f"{row}: {fine}, {ms} ms; before it {cls(before) if before else 'nobody'}; {' '.join(seen)}; {said[:170]!r}", flush=True)
def away():
    before = u.GetForegroundWindow()
    for front in ("what was there", "the person's window"):
        for whose, exe in (("ours", ours), ("main", main)):
            person = test.covers() if front != "what was there" else None
            if person: clicks_on(person)
            mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True); began = time.perf_counter(); until(lambda: "Number" in test.c.look(test.app)[1], 10, .1); touched = False; n = 0
            while (passed := time.perf_counter() - began) < 105:
                if passed > 85 and not touched: touched = True; print("   the person presses Shift", flush=True); u.keybd_event(0x10, 0, 0, 0); u.keybd_event(0x10, 0, 2, 0)
                lines = here.TRACE.read_text("utf8", errors="replace").splitlines() if here.TRACE.exists() else []; state = "after a key" if touched else "under 30 s" if passed < 29 else "over 31 s" if passed > 31 else "about 30 s"
                print(f"{passed:5.1f} s ", end=""); step(f"{whose}, behind {front}", ("address", "key", "menu")[n % 3], state); n += 1
                if passed > 25: print("\n".join("       " + l[:180] for l in (here.TRACE.read_text("utf8", errors="replace").splitlines()[len(lines):] if here.TRACE.exists() else []) if "front" in l or "held" in l), flush=True)
                time.sleep(.5)
            if person: person.kill(); person.wait()
def clicks_on(person):
    """In front as the person does it: a click on it."""
    u.SetCursorPos(300, 300); u.mouse_event(2, 0, 0, 0, 0); time.sleep(.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.5); print("in front:", cls(u.GetForegroundWindow() or 0), flush=True)
def like():
    for whose, exe in (("ours", ours), ("main", main), ("ours", ours), ("main", main)):
        mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True); until(lambda: "Number" in test.c.look(test.app)[1], 10, .1)
        for k in range(many):
            click(whose, "on, like the row")
            if not display(False): print("the display didn't go off", flush=True); continue
            until(lambda: not drawn(test.h), 5); test.changes(); test.c.look(test.app); print("   a step before it:", test.c.act(test.app, ("click", "Option 9999"))[1][:160].__repr__(), flush=True)
            click(whose, "off, like the row"); print("   still off:", DISPLAY[0] == 0, flush=True); display(True); time.sleep(1)
try:
    if sys.argv[3:]: {'away': away, 'after': after, 'like': like}[sys.argv[3]]()
    for k in range(0 if sys.argv[3:] else many):
        for whose, exe in (("ours", ours), ("main", main))[::1 if k % 2 else -1]:
            mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True); until(lambda: "Number" in test.c.look(test.app)[1], 10, .1); person = test.covers()
            try:
                click(whose, "on")
                person.kill(); person.wait(); person = test.covers()
                if not display(False): print("the display didn't go off", flush=True); continue
                time.sleep(1); test.c.look(test.app); click(whose, "off"); print("   still off:", DISPLAY[0] == 0, flush=True)
            finally: display(True); person.kill(); time.sleep(.5)
finally: ends.append(1); display(True); mcp.stop(); mcp.FULL = ours; test.w.close()
for row in sorted(got): print(f"SUM {row}: {dict(got[row])}, {sorted(late[row])} ms", flush=True)
