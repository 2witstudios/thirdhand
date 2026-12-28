"""Can a look have an OLD page with nothing locked? A page changes its words by itself, and then it is read, or an agent presses the button by the name it had.
The page's own record says what it was. Whether its window was really covered, minimised or unlit is looked at before and after each round, or the round doesn't count.

  covered.py BROWSER KIND:ROUNDS...     chrome or edge; ROUNDS of looks and as many of steps
     shown      covered, last used 5 s ago: thirdhand's preview window is still there
     real       covered, last used 60 s ago: the preview window has gone and comes again, as the product does it
     again      the same in less time: in this trial's program the preview window goes after 2 s
     missed     planted: the preview window never comes
     later      covered, and the browser is started after the preview window came
     minimised  the person minimised it
     unlit      covered, and the display is off
     unlit-seen in sight, and the display is off
"""
import collections, ctypes, os, random, re, statistics, subprocess, sys, threading, time, pathlib, json
from ctypes import wintypes as t
sys.path[:0] = [str(pathlib.Path(__file__).parent / "web")]
import here, mcp, session
from web import Web
u, dwm = ctypes.windll.user32, ctypes.windll.dwmapi; H = ctypes.c_void_p
for f in (u.FindWindowExW, u.GetWindow, u.GetTopWindow): f.restype = H
EACH = ctypes.WINFUNCTYPE(ctypes.c_int, H, H); BROWSER = sys.argv[1]
EXE = {} if BROWSER == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"}
def cls(h): b = ctypes.create_unicode_buffer(100); u.GetClassNameW(H(h), b, 100); return b.value
def pid_of(h): p = t.DWORD(); u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return p.value
def rect(h): r = t.RECT(); u.GetWindowRect(H(h), ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def tops():
    """Every visible window, from the top down."""
    got = []
    @EACH
    def each(h, _): u.IsWindowVisible(H(h)) and got.append(h); return True
    u.EnumWindows(each, None); return got
def window_of(pid): return next((h for h in tops() if pid_of(h) == pid and cls(h) == "Chrome_WidgetWin_1"), None)
def cloaked(h): v = t.DWORD(); dwm.DwmGetWindowAttribute(H(h), 14, ctypes.byref(v), 4); return v.value
def covered(h):
    """Whether one window above it hides all of it."""
    l, top, r, b = rect(h)
    for o in tops():
        if o == h: return False
        a = rect(o)
        if not cloaked(o) and not u.IsIconic(H(o)) and not u.GetWindowLongW(H(o), -20) & 0x80020 and a[0] <= l and a[1] <= top and a[2] >= r and a[3] >= b: return True
    return False
def preview():
    h = u.FindWindowExW(None, None, "TaskListThumbnailWnd", None); return bool(h and u.IsWindowVisible(H(h)))
def surface(h):
    """The window a page of Chromium is drawn for. It is the browser's, no page's. Shown, hidden, or not in the browser's window at all."""
    got = []
    @EACH
    def each(c, _):
        if cls(c) == "Chrome_RenderWidgetHostHWND": got.append(bool(u.IsWindowVisible(H(c))))
        return True
    u.EnumChildWindows(H(h), each, None); return "none" if not got else "shown" if any(got) else "hidden"
class Traces:
    """What changed while a look was taken, in ms from its start, looked at every 3 ms or so."""
    def __init__(self, h): self.h, self.got, self.on, self.began = h, [], True, time.time(); self.t = threading.Thread(target=self.run, daemon=True); self.t.start()
    def run(self):
        was = None
        while self.on:
            now = (("preview", preview()), ("surface", surface(self.h)))
            for x in now:
                if was is None or x not in was: self.got.append((round((time.time() - self.began) * 1000), *x))
            was = now; time.sleep(.002)
    def end(self): self.on = False; self.t.join(2); return self.got
person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True)
THEIRS = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
def cover(on): u.ShowWindow(H(THEIRS), 3 if on else 7); time.sleep(.3)
def until(so, seconds, every=.01):
    end = time.time() + seconds
    while not so() and time.time() < end: time.sleep(every)
    return bool(so())
def start(**env):
    for k in ("TRIAL_MISSED", "TRIAL_SOON"): os.environ.pop(k, None)
    os.environ.update(env); return mcp.start(full=True)
def seen(w): return w.state.get("seen")
def said(w, what, since, n=None): return next(((at, s) for at, s in w.posts[since:] if s["what"] == what and (n is None or s["n"] == n)), None)
def open_browser():
    cover(False); w = Web("old", **EXE); h = window_of(w.pid); u.SetWindowPos(H(h), None, 60, 60, 900, 560, 0x14); w.h = h; w.n = 0; return w
def reads(c, w):
    """What a look has: the number, or that the page is loading, or that it has none."""
    out = c.look(str(w.pid))[1]; m = re.search(r"Number (\d+)", out); return int(m[1]) if m else "loading" if "still loading" in out else "no page"
SUM = {}
def so(kind, w, before=False):
    """Whether it is as the kind says, by Windows' own word. Before a round also whether the preview window has gone, or is still there."""
    lit = session.SCREEN["now"] != "off"; is_min = bool(u.IsIconic(H(w.h))); cov = covered(w.h)
    ok = {"minimised": is_min and lit, "unlit": cov and not lit, "unlit-seen": not cov and not is_min and not lit}.get(kind, cov and not is_min and lit)
    if before and kind in ("again", "real", "shown", "missed"): ok = ok and preview() == (kind == "shown")
    return ok and session.flags() == 1 and session.desktop() == "Default", {"covered": cov, "minimised": is_min, "lit": lit, "preview": preview(), "surface": surface(w.h), "the browser says": seen(w)}
def fresh_start(kind, c, w):
    """The agent knows the page as it is now."""
    if kind == "missed": cover(False)
    ok = until(lambda: reads(c, w) == w.n, 10, .1)
    if kind == "missed": cover(True); until(lambda: seen(w) == "hidden", 6)
    return ok
def go(kind, c, w, k, deed):
    if not fresh_start(kind, c, w): print(f"ROUND {kind} {k}: the agent never knew the page to begin with", flush=True); return "never known", None
    if kind == "minimised": here.minimise(w.pid)
    time.sleep({"shown": 5, "real": 60, "again": 3.5}.get(kind, 1.5)); old, since = w.n, len(w.posts)
    w.n += 1; w.goes.put(str(w.n)); came = until(lambda: said(w, "changed", since, w.n), 5)
    if not came: print(f"ROUND {kind} {k}: the page didn't change", flush=True); return "the page didn't change", None
    changed = said(w, "changed", since, w.n)[1]; lag = random.uniform(.3, 1.2); time.sleep(lag); good, was = so(kind, w, True); drawn = bool(said(w, "drawn after changed", since, w.n)); trace, t0, looks = Traces(w.h), time.time(), []; told = ""
    if deed:
        presses = w.state["presses"]; _, out, ms = c.act(str(w.pid), ("click", f"Option {old}")); took = round((time.time() - t0) * 1000); until(lambda: said(w, "pressed", since), 1); hit = said(w, "pressed", since)
        told = "done" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent" if "SENT" in out else "refused"; first = f"pressed what is now another button, told {told}" if hit else "nothing pressed, " + told
    limit = 3 if kind == "missed" else 8
    while time.time() - t0 < limit:
        a = time.time(); r = reads(c, w); looks.append((round((a - t0) * 1000), round((time.time() - t0) * 1000), r))
        if r == w.n: break
        time.sleep(.02)
    if not deed: first = {w.n: "new", old: "OLD"}.get(looks[0][2], str(looks[0][2]))
    after, now = so(kind, w) if kind != "minimised" else (True, {}); traces = trace.end(); true_at = looks[-1][0] if looks[-1][2] == w.n else None
    page = [(round((at - t0) * 1000), s["what"], s["seen"], s["n"]) for at, s in w.posts[since:] if at > t0]
    print(f"ROUND {kind} {k} {'step' if deed else 'look'} | counts {good and after} | {first} | true in the look begun at {true_at} ms | {lag:.2f} s after the change, drawn before: {drawn}, it said it was {changed['seen']} | before {was} | looks (begun, ended, what) {looks[:6]}{'...' if len(looks) > 6 else ''} | Windows {traces[:10]} | page {page[:8]}" + (f" | {re.sub(chr(10), ' ', out)[:220]}" if deed else ""), flush=True)
    return (first if good and after else "DOESN'T COUNT"), (true_at if not deed else None)
def kind_of(name, rounds):
    c = start(**({"TRIAL_SOON": "1"} if name == "again" else {"TRIAL_MISSED": "1"} if name == "missed" else {})); got = {False: collections.Counter(), True: collections.Counter()}; times = []; w = None
    if name == "later": other = open_browser(); reads(c, other)
    try:
        if name != "later": w = open_browser(); cover(name != "unlit-seen" and name != "minimised")
        if name.startswith("unlit"): until(lambda: reads(c, w) == w.n, 10, .1); print("UNLIT", session.screen_off(), flush=True)
        for k in range(2 * rounds):
            if name == "later": w = open_browser(); cover(True); reads(c, other)
            if name.startswith("unlit") and session.SCREEN["now"] != "off": print("LIT AGAIN", flush=True); session.screen_off()
            try: r, at = go(name, c, w, k, bool(k % 2))
            finally:
                if name == "later": w.close()
            got[bool(k % 2)][r] += 1
            if at is not None: times.append(at)
    finally:
        if name.startswith("unlit"): session.screen_on()
        cover(True); (other if name == "later" else w) and (other if name == "later" else w).close()
        SUM[name] = (dict(got[False]), dict(got[True]), f"the first true look began after, ms: median {statistics.median(times):.0f}, longest {max(times)}" if times else "never true"); print("SUM", BROWSER, name, SUM[name], flush=True)
print("SCREEN", session.state(), flush=True); session.touched()
v = here.sh("powershell", "-NoProfile", "-Command", "(Get-Item '%s').VersionInfo.ProductVersion" % (pathlib.Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe" if BROWSER == "chrome" else pathlib.Path(os.environ["ProgramFiles(x86)"]) / "Microsoft/Edge/Application/msedge.exe")).stdout.strip(); print("VERSION", BROWSER, v, flush=True)
bad = 0
try:
    for a in sys.argv[2:]:
        name, _, n = a.partition(":"); print(f"\n== {name}", flush=True)
        try: kind_of(name, int(n))
        except Exception: import traceback; traceback.print_exc(); bad = 1
finally:
    print("\n| | first look | an agent's step by the old name | |\n|---|---|---|---|")
    for name, (looks, steps, times) in SUM.items(): print(f"| {BROWSER} {v}, {name} | {looks} | {steps} | {times} |")
    person.terminate(); mcp.stop()
sys.exit(bad)
