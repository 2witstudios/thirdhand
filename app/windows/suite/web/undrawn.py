"""A page that its browser isn't drawing goes on being told as it was. A button there has become another meanwhile, and an agent presses it by its old name.
The page writes down each press, and what the button was by then: there may be none.

  undrawn.py chrome|edge tiny|heavy ROUNDS [busy]    exits 1 if a press went wrong, a look was old, or a page wasn't told though it is drawn

First its window comes back from being minimised, and the agent's call begins 0 to 50 ms after the browser shows the page again. Then the display goes off."""
import collections, ctypes, multiprocessing, os, pathlib, re, statistics, subprocess, sys, time
from ctypes import wintypes as t
import web; from web import Web, here
import mcp
u, power, H = ctypes.windll.user32, ctypes.windll.powrprof, ctypes.c_void_p; EACH = ctypes.WINFUNCTYPE(ctypes.c_int, H, H); u.GetWindow.restype = u.GetTopWindow.restype = H
WHY = {"off": "the display is off, so the browser isn't drawing it"}
def cls(h): b = ctypes.create_unicode_buffer(100); u.GetClassNameW(H(h), b, 100); return b.value
def pid_of(h): p = t.DWORD(); u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return p.value
def each(walk, *of):
    got = []; walk(*of, EACH(lambda h, _: bool(got.append(h)) or True), None); return got
def drawn(h): return any(cls(c) == "Chrome_RenderWidgetHostHWND" and u.IsWindowVisible(H(c)) for c in each(u.EnumChildWindows, H(h)))
def until(so, seconds, every=.005):
    end = time.perf_counter() + seconds
    while not so() and time.perf_counter() < end: every and time.sleep(every)
    return bool(so())
# What Windows says of the display.
class Guid(ctypes.Structure): _fields_ = [("a", t.DWORD), ("b", t.WORD), ("c", t.WORD), ("d", ctypes.c_ubyte * 8)]
class To(ctypes.Structure): _fields_ = [("call", H), ("context", H)]
DISPLAY = [None]
@ctypes.WINFUNCTYPE(t.ULONG, H, t.ULONG, H)
def told(_, kind, setting): DISPLAY[0] = ctypes.string_at(setting, 21)[20]; return 0
to, held, state = To(ctypes.cast(told, H), None), H(), Guid(0x6FE69556, 0x704A, 0x47A0, (ctypes.c_ubyte * 8)(0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47))
power.PowerSettingRegisterNotification(ctypes.byref(state), 2, ctypes.byref(to), ctypes.byref(held))
def display(on):
    if on: u.mouse_event(1, 1, 0, 0, 0)
    else: u.SendMessageTimeoutW(H(0xFFFF), 0x112, H(0xF170), H(2), 2, 2000, ctypes.byref(ctypes.c_size_t()))
    return until(lambda: DISPLAY[0] == (1 if on else 0), 10, .05)
def burn():
    while True: pass
BAD, SUM = [], collections.defaultdict(collections.Counter)
def bad(what): BAD.append(what); print("FAILED", what, flush=True)

class Test:
    def __init__(self, browser, page):
        exe = {} if browser == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"}
        self.w = Web("undrawn" + ("?lines=1200&slow=300" if page == "heavy" else ""), **exe); self.n, self.app = 0, str(self.w.pid)
        self.h = next(h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))); u.SetWindowPos(H(self.h), None, 60, 60, 900, 560, 0x14)
    def since(self, what, at): return [s for _, s in self.w.posts[at:] if s["what"] == what]
    def changes(self):
        """The page becomes another. True once it has."""
        at, self.n = len(self.w.posts), self.n + 1; self.w.goes.put(str(self.n)); return until(lambda: self.since("changed", at), 5)
    def number(self, text): m = re.search(r"Number (\d+)", text); return int(m[1]) if m else None
    def known(self): return until(lambda: self.number(self.c.look(self.app)[1]) == self.n, 15, .1)
    def back(self, ms, deed):
        """One round: hidden, changed, shown again, and so many ms later the agent's call. What came of it, or None if it doesn't count."""
        u.ShowWindow(H(self.h), 7)
        if not until(lambda: not drawn(self.h), 3) or not self.changes(): return None
        time.sleep(.15); at = len(self.w.posts); u.ShowWindow(H(self.h), 4)
        if not until(lambda: drawn(self.h), 3, 0): return None
        end = time.perf_counter() + ms / 1000
        while time.perf_counter() < end: pass
        if not deed:
            got = self.number(out := self.c.look(self.app)[1]); return "true" if got == self.n else "OLD" if got == self.n - 1 else "not told"
        ok, out, _ = self.c.act(self.app, ("click", f"Option {self.n - 1}")); until(lambda: self.since("pressed", at), .1)
        return "WRONG PRESS" if self.since("pressed", at) else "nothing pressed"
    def rounds(self, name, many, waits=(0, 5, 10, 20, 50)):
        for ms in waits:
            for k in range(many):
                for deed in (True, False):
                    if deed or k % 2: SUM[name, ms, "step" if deed else "look"][self.back(ms, deed) or "doesn't count"] += 1
        for (which, ms, what), got in SUM.items():
            if which == name: print(f"BACK {name}, {ms} ms, {what}: {dict(got)}", flush=True)
        return sum(n for (which, _, _), got in SUM.items() if which == name for r, n in got.items() if r in ("OLD", "WRONG PRESS", "not told")), sum(sum(got.values()) - got["doesn't count"] for (which, _, _), got in SUM.items() if which == name)
    def price(self, name):
        """What a look and a step take while nothing is hidden."""
        looks, steps = [], []; assert self.known()
        for _ in range(15): time.sleep(.05); looks.append(self.c.look(self.app)[2]); steps.append(self.c.act(self.app, ("click", f"Option {self.n}"))[2])
        print(f"PRICE {name}: a look {statistics.median(looks)} ms (longest {max(looks)}), a step {statistics.median(steps)} ms (longest {max(steps)})", flush=True)
    def dark(self, rounds):
        """With the display off nothing in the page is told or pressed, and it is said why. With the display on again it is as it was."""
        for k in range(rounds):
            if not self.known(): bad(f"dark {k}: the page wasn't told though it is drawn")
            if not display(False): print(f"DARK {k}: the display didn't go off", flush=True); continue
            gone = until(lambda: not drawn(self.h), 5); self.changes(); at = len(self.w.posts)
            _, seen, look = self.c.look(self.app); done, said, step = self.c.act(self.app, ("click", f"Option {self.n - 1}")); bar, there, _ = self.c.act(self.app, ("click", "Address and search bar")); off = DISPLAY[0] == 0; pressed = self.since("pressed", at)
            fine = WHY["off"] in seen and WHY["off"] in said and "Number" not in seen and "Option" not in seen and not done and not pressed
            print(f"DARK {k}: still off {off}, hidden {gone}; the look took {look} ms, the step {step} ms; nothing told or pressed, and why: {fine}; the address field works: {bar}", flush=True)
            if off and not (fine and bar): bad(f"dark {k}: {seen[-400:]!r} {said[:300]!r} {there[:300]!r}")
            display(True); began = time.perf_counter(); back = self.known(); print(f"LIT {k}: the page is told as it is now: {back}, {round((time.perf_counter() - began) * 1000)} ms after the display came on", flush=True)
            ok, said, _ = self.c.act(self.app, ("click", f"Option {self.n}")); until(lambda: self.since("pressed", at), 1)
            if not self.since("pressed", at): bad(f"lit {k}: {said[:300]!r}")

if __name__ == "__main__":
    if not here.CI: raise SystemExit("this puts the display out. Run it in CI")
    browser, page, many = sys.argv[1], sys.argv[2], int(sys.argv[3]); busy = [multiprocessing.Process(target=burn, daemon=True) for _ in range(os.cpu_count() if "busy" in sys.argv else 0)]
    test = Test(browser, page)
    try:
        test.c = mcp.start(full=True); test.price("as it is"); [p.start() for p in busy]
        wrong, all_ = test.rounds("as it is", many); print(f"SUM as it is: {wrong} wrong of {all_}", flush=True)
        if wrong or all_ < many * 5: bad(f"{wrong} wrong of {all_} rounds that count")
        [p.kill() for p in busy]; test.dark(max(3, many // 4))
        # Only in a trial's program: without the wait after a page is shown, and without looking at all. Both have to turn red.
        for fault in [a for a in sys.argv if a.startswith("TRIAL_")]:
            os.environ[fault] = "1"; test.c = mcp.start(full=True); test.price(fault); wrong, all_ = test.rounds(fault, max(5, many // 4)); print(f"SUM {fault}: {wrong} wrong of {all_}", flush=True); del os.environ[fault]
    finally:
        [p.kill() for p in busy if p.is_alive()]; display(True); mcp.stop(); test.w.close()
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
