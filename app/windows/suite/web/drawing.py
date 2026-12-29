"""What the tests of pages that a browser isn't drawing share: the page, its browser's window, what Windows says of both, and the counts."""
import collections, ctypes, json, multiprocessing, os, pathlib, random, re, statistics, subprocess, sys, threading, time, traceback, winreg
from ctypes import wintypes as t
import web; from web import Web, here
import mcp
u, power, H = ctypes.windll.user32, ctypes.windll.powrprof, ctypes.c_void_p; EACH = ctypes.WINFUNCTYPE(ctypes.c_int, H, H); u.GetWindow.restype = u.GetTopWindow.restype = u.WindowFromPoint.restype = u.GetAncestor.restype = H
WHY = {"off": "the display is off, so the browser isn't drawing it"}
def cls(h): b = ctypes.create_unicode_buffer(100); u.GetClassNameW(H(h), b, 100); return b.value
def pid_of(h): p = t.DWORD(); u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return p.value
def each(walk, *of):
    got = []; walk(*of, EACH(lambda h, _: bool(got.append(h)) or True), None); return got
def drawn(h): return any(cls(c) == "Chrome_RenderWidgetHostHWND" and u.IsWindowVisible(H(c)) for c in each(u.EnumChildWindows, H(h)))
def top_at(x, y): return u.GetAncestor(u.WindowFromPoint(t.POINT(x, y)), 2)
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
class Class(ctypes.Structure): _fields_ = [("style", t.UINT), ("proc", H), ("a", ctypes.c_int), ("b", ctypes.c_int), ("inst", H), ("icon", H), ("cursor", H), ("brush", H), ("menu", t.LPCWSTR), ("name", t.LPCWSTR)]
def previews_end():
    """Chrome draws covered pages from when a window of this class comes until one goes, and by the class it has when Chrome hears of that. thirdhand's own is gone at once with
    its process, so Chrome never hears it, and no page would count as covered after the first."""
    name = "TaskListThumbnailWnd"; u.CreateWindowExW.restype = H; u.RegisterClassW(ctypes.byref(Class(proc=ctypes.cast(u.DefWindowProcW, H).value, name=name)))
    h = H(u.CreateWindowExW(0x08000080, name, None, 0x80000000, -32000, -32000, 1, 1, None, None, None, None)); u.ShowWindow(h, 4); u.ShowWindow(h, 0); time.sleep(.2); u.DestroyWindow(h); ENDED[0] += 1
ENDED = [0]
# Only for a page that was in sight all along: old, and its script hadn't let go for 0.3 s yet. Whether it was painted is counted apart.
YET, MEANWHILE, PAINTED = ", but it wasn't painted yet", ", painted while the look ran", ", though it was painted"
BAD, SUM, CLOCKS, WINDOWS, SAID = [], collections.defaultdict(collections.Counter), {}, [], collections.defaultdict(collections.Counter)
def listen(pid):
    """Writes down when each window that a page is drawn in is made, shown, hidden and gone."""
    NAMES, known, m = {0x8000: "made", 0x8001: "gone", 0x8002: "shown", 0x8003: "hidden"}, set(), t.MSG()
    @ctypes.WINFUNCTYPE(None, H, t.DWORD, H, t.LONG, t.LONG, t.DWORD, t.DWORD)
    def heard(_, event, w, obj, *more):
        if event in NAMES and obj == 0 and w and (w in known or cls(w) == "Chrome_RenderWidgetHostHWND"): known.add(w); WINDOWS.append((NAMES[event], w, time.perf_counter()))
    u.SetWinEventHook.argtypes = [t.DWORD, t.DWORD, H, H, t.DWORD, t.DWORD, t.DWORD]; u.SetWinEventHook.restype = H; assert u.SetWinEventHook(0x8000, 0x8003, None, ctypes.cast(heard, H), pid, 0, 0)
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
def wrong_of(got): return got["OLD"] + got["WRONG PRESS"]
def nothing(row, out):
    """Why a step pressed nothing, by its own words. If it didn't get as far as the page, the round says nothing of it."""
    SAID[row][re.sub(r"\d+", "#", " ".join(out.split()))[:170]] += 1; return "doesn't count" if "isn't running" in out else "nothing pressed"
def reasons():
    for row, got in SAID.items(): print(f"WHY NOTHING WAS PRESSED, {row}:", *(f"\n   {n} x {why}" for why, n in got.most_common(6)), flush=True)
# What thirdhand says of its looks, if a trial has it written into a file.
SAYS = here.OUT / "said.txt"
def said_size(): return SAYS.stat().st_size if SAYS.exists() else 0
def said_since(at): return SAYS.read_bytes()[at:].decode(errors="replace").splitlines() if SAYS.exists() else []
def bad(what): BAD.append(what); print("FAILED", what, flush=True)

class Page:
    def __init__(self, browser, page):
        exe = {} if browser == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"}
        self.page = {"heavy": "undrawn?lines=1200", "tiny": "undrawn?deep=30"}.get(page, page); self.w = Web(self.page, **exe); self.n, self.slow, self.app, self.windows, self.busy = 0, 0, str(self.w.pid), 1, "busy" in sys.argv
        self.h = next(h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))); u.SetWindowPos(H(self.h), None, 60, 60, 900, 560, 0x14)
    def since(self, what, at): return [s for _, s in self.w.posts[at:] if s["what"] == what]
    def changes(self):
        """The page becomes another. True once it has."""
        at, self.n = len(self.w.posts), self.n + 1; self.w.goes.put(f"{self.n} {self.slow}"); return until(lambda: self.since("changed", at), 5)
    def number(self, text): m = re.search(r"Number (\d+)", text); return int(m[1]) if m else None
    def tells_all(self, text):
        """Whether the page is told as it is now, and with it that of the browser's other window, if it has one with the same page."""
        all_ = [int(n) for n in re.findall(r"Number (\d+)", text)]; return len(all_) == 2 and self.n in all_ and f"Option {self.n}" in text if self.windows == 2 else all_[:1] == [self.n]
    def reads(self):
        """What is told, and how long that took. An answer ends after 16,000 characters: of two windows with a long page the second isn't in it, so there it is asked for by name."""
        if self.windows == 1: _, seen, ms = self.c.look(self.app); return seen, ms
        _, seen, ms = self.c.look(self.app, filter="Number"); return seen + self.c.look(self.app, filter="Option")[1], ms
    def known(self): return until(lambda: self.tells_all(self.reads()[0]), 15, .1)
    def clock(self, me):
        """What the page's clock is in ours. Both count the same ticks of the computer, from another moment: it lies between these two."""
        for _ in range(12):
            at = len(self.w.posts); self.w.goes.put("tick")
            if not until(lambda: self.since("tick", at), 5, 0): raise LookupError("the page doesn't say its clock")
            tick = self.since("tick", at)[-1]
            if tick["me"] == me: low, high = CLOCKS.get(me, (-1e12, 1e12)); CLOCKS[me] = max(low, self.w.sent[-1] - tick["t"] / 1000), min(high, tick["came"] - tick["t"] / 1000)
        return CLOCKS[me]
    def sort(self, at, began=None, ended=None):
        """Of an old look between these two, or of the press that came. Nothing: the script had let go 0.3 s before, or that isn't known. Else by when the change was
        painted. A press the page writes down itself, by the clock it paints by. Of a look what lies within the gap between the two clocks counts against us."""
        page = [next(iter(self.since(what, at)), None) for what in ("free", "painted")]
        if None in page: return ""
        free, painted = page
        if began is None:
            press = self.since("pressed", at)[0]
            if len({press["me"], free["me"], painted["me"]}) > 1 or press["t"] - free["t"] > 300: return ""
            return PAINTED if painted["t"] <= press["t"] else YET
        if free["me"] not in CLOCKS: return ""
        low = CLOCKS[free["me"]][0]; painted = painted["t"] / 1000 + low
        return "" if ended - free["t"] / 1000 - low > .3 else PAINTED if painted < began else MEANWHILE if painted < ended else YET
    def knows_its_clock(self):
        """Once for each page, before anything keeps the computer busy, as the two clocks are known the better the quicker the page answers."""
        at = len(self.w.posts); self.changes(); me = self.since("changed", at)[-1]["me"]
        if me not in CLOCKS: low, high = self.clock(me); print(f"   the page's clock is known to {(high - low) * 1000:.1f} ms", flush=True)
    def covers(self):
        """The person's window over the page, which our preview goes on having drawn."""
        person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); over = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
        u.SetWindowPos(H(over), H(-1), 40, 40, 940, 600, 0x10); time.sleep(.3); return person
    def mine(self): return [h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))]
    def opens_another(self):
        """A second window of the browser with the same page. That one is never told what to do next."""
        before, self.w.parks = self.mine(), 1; subprocess.run([here.ours[self.w.profile].args[0], f"--user-data-dir={self.w.profile}", "--new-window", self.w.url + self.page], timeout=20)
        if not until(lambda: set(self.mine()) - set(before), 10, .1) or not until(lambda: not self.w.parks, 10, .1): self.w.parks = 0; return bad(f"two windows: the second didn't open: {len(set(self.mine()) - set(before))} new")
        other = next(iter(set(self.mine()) - set(before))); u.SetWindowPos(H(other), None, 300, 160, 700, 500, 0x14); self.windows = 2; return other
    def closes(self, other): self.windows = 1; u.PostMessageW(H(other), 0x10, None, None); until(lambda: other not in self.mine(), 5, .1)
