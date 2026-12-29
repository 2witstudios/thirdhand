"""A page that its browser isn't drawing goes on being told as it was. A button there has become another meanwhile, and an agent presses it by its old name.
The page writes down each press, and what the button was by then: there may be none.

  undrawn.py chrome|edge tiny|heavy ROUNDS [busy]    exits 1 if a press went wrong, a look was old, or a page wasn't told though it is drawn

First its window comes back from being minimised, and the agent's call begins 0 to 50 ms after the browser shows the page again. Then it is covered, as pages are
all day, and changed, and thirdhand itself brings it back and is to do a step at once. Then the display goes off."""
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

class Test:
    def __init__(self, browser, page):
        exe = {} if browser == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"}
        self.page = "undrawn" + ("?lines=1200" if page == "heavy" else "?deep=30"); self.w = Web(self.page, **exe); self.n, self.slow, self.app, self.windows, self.busy = 0, 0, str(self.w.pid), 1, "busy" in sys.argv
        self.h = next(h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))); u.SetWindowPos(H(self.h), None, 60, 60, 900, 560, 0x14)
    def since(self, what, at): return [s for _, s in self.w.posts[at:] if s["what"] == what]
    def changes(self):
        """The page becomes another. True once it has."""
        at, self.n = len(self.w.posts), self.n + 1; self.w.goes.put(f"{self.n} {self.slow}"); return until(lambda: self.since("changed", at), 5)
    def number(self, text): m = re.search(r"Number (\d+)", text); return int(m[1]) if m else None
    def tells_all(self, text):
        """Whether the page is told as it is now, and with it that of the browser's other window, if it has one with the same page."""
        all_ = [int(n) for n in re.findall(r"Number (\d+)", text)]; return len(all_) == 2 and self.n in all_ and f"Option {self.n}" in text if self.windows == 2 else all_[:1] == [self.n]
    def known(self): return until(lambda: self.tells_all(self.c.look(self.app)[1]), 15, .1)
    def back(self, ms, deed):
        """One round: hidden, changed, shown again, and so many ms later the agent's call. What came of it, or None if it doesn't count."""
        u.ShowWindow(H(self.h), 7)
        if not until(lambda: not drawn(self.h), 3) or not self.changes(): return None
        # At once: with every processor busy thirdhand may not even have heard yet that it was hidden.
        at = len(self.w.posts); u.ShowWindow(H(self.h), 4)
        if not until(lambda: drawn(self.h), 3, 0): return None
        end = time.perf_counter() + ms / 1000
        while time.perf_counter() < end: pass
        if not deed:
            got = self.number(out := self.c.look(self.app)[1]); return "true" if got == self.n else "OLD" if got == self.n - 1 else "not told"
        ok, out, _ = self.c.act(self.app, ("click", f"Option {self.n - 1}")); until(lambda: self.since("pressed", at), self.slow / 1000 + .1)
        return "WRONG PRESS" if self.since("pressed", at) else nothing(f"back, busy for {self.slow} ms", out)
    def covered(self, name, many):
        """Under a window of the person's, and with a thirdhand that has only begun: it has the page drawn, and goes by what that is now."""
        person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); over = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start(); got = collections.Counter()
        try:
            for k in range(many):
                # Always on top while it covers: a program that isn't in front can't put its window over the others by showing it.
                u.SetWindowPos(H(over), H(-2), 0, 0, 0, 0, 0x13); u.ShowWindow(H(over), 7); u.ShowWindow(H(self.h), 4); mcp.stop(); previews_end(); u.ShowWindow(H(over), 4); u.SetWindowPos(H(over), H(-1), 40, 40, 940, 600, 0x10); time.sleep(.1)
                over_it = all(top_at(x, y) == over for x in (62, 510, 958) for y in (62, 340, 618))
                if not over_it or not until(lambda: not drawn(self.h), 8) or not self.changes(): got["doesn't count"] += 1; print(f"   covered {k}: their window lies over it {over_it}, still drawn {drawn(self.h)}", flush=True); continue
                self.c = mcp.start(full=True); hidden = not drawn(self.h); at = len(self.w.posts)
                if k % 2 and self.number(self.c.look(self.app)[1]) == self.n - 1: got["OLD"] += 1
                _, out, _ = self.c.act(self.app, ("click", f"Option {self.n - 1}")); until(lambda: self.since("pressed", at), .1)
                got["WRONG PRESS" if self.since("pressed", at) else nothing("covered", out) if hidden else "doesn't count"] += 1; at = len(self.w.posts); _, out, _ = self.c.act(self.app, ("click", f"Option {self.n}"))
                if not until(lambda: self.since("pressed", at), 1): got["the right one isn't pressed"] += 1; print("  ", out[:400], flush=True)
        finally: person.kill(); print(f"   covered: THE TEST ITSELF ended the previews, {ENDED[0]} times by now, so this says nothing of how thirdhand ends them", flush=True)
        print(f"COVERED {name}: {dict(got)}", flush=True); return got
    def never_hidden(self, name, many, slow):
        """Drawn all the while and known for long, it changes, and its script is busy right after, or once that is painted. While it is busy it is told as it was: a
        known limit, with its numbers. Still old 0.3 s after its script let go is red. A quarter each: the call begins at once; once the change is painted; 0.3 s after
        the script let go, with nothing asked before, of either. Half are looks."""
        got = collections.Counter(); assert self.known(); self.knows_its_clock()
        for k in range(many):
            first, after = k // 2 % 2, k // 4 % 2; kind = f"{'painted, then busy' if first else 'busy at once'}{', 0.3 s after' if after else ''}: "
            assert self.known(); at, self.n = len(self.w.posts), self.n + 1; self.w.goes.put(f"{self.n} {slow} {'paints' if first else 'now'}")
            fine = until(lambda: self.since("free" if after else "painted" if first else "changed", at), slow / 1000 + 5, 0); after and time.sleep(.3); began = time.perf_counter()
            if k % 2: seen = self.number(self.c.look(self.app)[1]); ended = time.perf_counter(); what = "true" if seen == self.n else "OLD" if seen == self.n - 1 else "not told"
            else: _, out, _ = self.c.act(self.app, ("click", f"Option {self.n - 1}"))
            fine = until(lambda: self.since("free", at) and self.since("painted", at), slow / 1000 + 5) and fine
            if not k % 2: time.sleep(.2); what = "WRONG PRESS" if self.since("pressed", at) else nothing("never hidden", out)
            if what in ("OLD", "WRONG PRESS"): what += self.sort(at, *((began, ended) if what == "OLD" else ()))
            got[kind + what if fine else "doesn't count"] += 1
        ours = sum(n for what, n in got.items() if what.endswith(("OLD", "WRONG PRESS"))); sorts = {s[2:]: sum(n for what, n in got.items() if what.endswith(s)) for s in (PAINTED, MEANWHILE, YET)}
        print(f"NEVER HIDDEN, {name}, its script busy for {slow / 1000} s: {ours} still old 0.3 s after it let go; old before that: {sorts}; of {many}: {dict(got)}", flush=True)
        if ours or got["doesn't count"] > many // 4: bad(f"never hidden, {name}, {slow} ms: {dict(got)}")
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
    def hides(self, name, k, slow, ahead, home):
        """Another page is in the tab, and the one that is kept, or was made ready, is hidden: the number it has, and the word that brings it."""
        at = len(self.w.posts); self.w.goes.put(f"go {home}")
        if not until(lambda: self.since("open", at), 10): raise RuntimeError(f"{name}: the page didn't open")
        self.n = 0; self.knows_its_clock(); assert self.known(); at = len(self.w.posts)
        if ahead:
            there = f"{home}{'&' if '?' in home else '?'}ahead={slow}&k={k}"; self.w.goes.put(f"ahead {there}"); ready = until(lambda: self.since("readied", at), 6); time.sleep(.5); return (40, f"go {there}") if ready else None
        self.changes(), self.changes(); was, at = self.n, len(self.w.posts); self.w.goes.put(f"keep {slow} {home.replace('127.0.0.1', 'localhost')}"); ready = until(lambda: self.since("open", at), 10)
        self.n = 0; assert self.known(); time.sleep(3.2); assert self.known(); return (was, "back") if ready else None
    def through(self, name, many, ahead):
        """Looks that go on right through the change from one page to the other. For a moment a browser could show the new page's name while the last page's window, shown for minutes, is still
        there. So whatever a look says, the page that comes isn't told before it has been in sight for 3 s."""
        got, soon = collections.Counter(), []
        for k in range(many):
            if not (ready := self.hides(name, k, 0, ahead, self.w.url + "undrawn?lines=1200")): got["it wasn't made ready"] += 1; continue
            was, word = ready; said = said_size(); at = len(self.w.posts); WINDOWS.clear(); looks = []; threading.Timer(random.uniform(0, .4), self.w.goes.put, (word,)).start(); end = time.perf_counter() + 12
            while time.perf_counter() < end:
                began = time.perf_counter(); number = self.number(self.c.look(self.app)[1]); looks.append((began, time.perf_counter(), number))
                if number in (was, was + 1): break
            shown = [when for e, _, when in WINDOWS if e == "shown"]; self.n = was + 1
            if not self.since("ahead" if ahead else "kept", at) or not shown: got["it was made anew"] += 1; continue
            told = number in (was, was + 1); after = round((looks[-1][1] - shown[-1]) * 1000); what = "never told" if not told else "TOO SOON" if after < 2900 else "in time"; got[what] += 1; soon.append(after)
            print(f"   {name} {k}: {what}, {after} ms after its window was shown; looks, in ms from then: {' '.join(f'{(b - shown[-1]) * 1000:.0f}..{(e - shown[-1]) * 1000:.0f}:{n}' for b, e, n in looks[-6:])}; windows: {' '.join(f'{e}:{w:x}@{(when - shown[-1]) * 1000:.0f}' for e, w, when in WINDOWS)}", flush=True)
            if what != "in time" or k < 2: print("".join(f"      | {l}\n" for l in said_since(said)[-40:]), end="", flush=True)
        print(f"THROUGH {name}: {dict(got)} of {many}; told at the soonest {min(soon or [0])} ms after its window was shown", flush=True); return got
    def at_once(self, name, slow, waits, young=0, most=60, page=None, ends=9e9):
        """A page that is made ready ahead, and a link to it so many ms after it is. Its window can be as new as that of any link then, and yet the page was hidden. It becomes another as it is shown.
        `young`: go on until so many windows were made less than 50 ms before the last one went, or it was tried `most` times."""
        got, home, k, ages, ends = collections.defaultdict(collections.Counter), self.w.url + (page or self.page), 0, [], time.time() + ends
        while (k < len(waits) or sum(a < 50 for a in ages) < young and k < most) and time.time() < ends:
            wait = waits[k % len(waits)]; at = len(self.w.posts); self.w.goes.put(f"go {home}")
            if not until(lambda: self.since("open", at), 10): raise RuntimeError(f"{name}: the page didn't open")
            self.n = 0; assert self.known(); there = f"{home}{'&' if '?' in home else '?'}ahead={slow}&k={name[:3]}{slow}{k}{'&turns=1' if wait >= 5000 else ''}".replace(" ", ""); at = len(self.w.posts); said = said_size(); WINDOWS.clear(); self.w.goes.put(f"atonce {there} {wait}" if page else f"ahead {there}"); k += 1
            if page: until(lambda: self.since("ahead", at) or self.since("open", at), 10, 0)
            elif until(lambda: self.since("readied", at), 6, 0): wait and time.sleep(wait / 1000); self.w.goes.put(f"go {there}"); until(lambda: self.since("ahead", at) or self.since("open", at), 10, 0)
            else: self.w.goes.put(f"go {there}")
            if not self.since("ahead", at): got["any age"]["it wasn't ready when it was shown"] += 1; continue
            began = time.perf_counter()
            if k % 2: out, how = self.c.look(self.app)[1], "look"; number = self.number(out); what = "true" if number == 41 else "OLD" if number in range(30, 41) else "not told"
            else: _, out, _ = self.c.act(self.app, ("click", "Option 40")); how = "step"; until(lambda: self.since("pressed", at), slow / 1000 + .3); what = "WRONG PRESS" if self.since("pressed", at) else nothing(name, out)
            took = round((time.perf_counter() - began) * 1000); until(lambda: self.since("painted", at), 5); self.n = 41
            shown = [(w, when) for e, w, when in WINDOWS if e == "shown"]; hidden = [when for e, _, when in WINDOWS if e == "hidden"]; made = {w: when for e, w, when in WINDOWS if e == "made"}
            age = round((hidden[0] - made[shown[-1][0]]) * 1000) if shown and hidden and shown[-1][0] in made else None; ages += [age] if age is not None else []
            row = "age not known" if age is None else "under 50 ms" if age < 50 else "older"; got[row][what] += 1; got[row]["taken over"] += how == "look" and took < 2500 and what in ("true", "OLD")
            print(f"   {name}, busy {slow} ms, link after {wait} ms: its window was made {age} ms before the last one went; {how}: {what} after {took} ms", flush=True)
            print("".join(f"      | {l}\n" for l in said_since(said) if "from one page to another" in l), end="", flush=True)
            if what == "not told": print(f"      {out[-500:]!r}", flush=True)
        for row, all_ in got.items(): print(f"SUM {name}, busy {slow} ms, {row}: {wrong_of(all_)} wrong; {dict(all_)}", flush=True)
        return got
    def moves_on(self, name, many, slow, ahead=False):
        """Back to a page that the browser kept, or on to one it made ready ahead. Both were hidden, and come in the same tab just as another goes.
        Such a page becomes another as it is shown, and then its script is busy. Only rounds count in which the page says it was so."""
        got = collections.Counter()
        for k in range(many):
            if not (ready := self.hides(name, k, slow, ahead, self.w.url + self.page)): got["it wasn't made ready"] += 1; continue
            was, word = ready
            at = len(self.w.posts); WINDOWS.clear(); self.w.goes.put(word); came = lambda: self.since("ahead" if ahead else "kept", at)
            until(lambda: came() or self.since("open", at), 10, 0)
            if not came(): got["it was made anew"] += 1; continue
            began = time.perf_counter()
            if k % 2: number = self.number(out := self.c.look(self.app)[1]); what = "true" if number == was + 1 else "OLD" if number == was else "not told"
            else: _, out, _ = self.c.act(self.app, ("click", f"Option {was}")); until(lambda: self.since("pressed", at), slow / 1000 + .3); what = "WRONG PRESS" if self.since("pressed", at) else nothing(name, out)
            took = round((time.perf_counter() - began) * 1000)
            got["without the wait"] += k % 2 and took < 2500 and what in ("true", "OLD")
            got[what] += 1; print(f"   {name} {k}: {what} after {took} ms; its windows: {' '.join(f'{e}:{w:x}@{(when - began) * 1000:.0f}' for e, w, when in WINDOWS)}", flush=True)
            until(lambda: self.since("painted", at), 5); self.n = was + 1
        counted = got["true"] + got["nothing pressed"] + wrong_of(got); print(f"SUM {name}, busy for {slow / 1000} s: {wrong_of(got)} wrong of {counted} that count, of {many}: {dict(got)}", flush=True); return got, counted
    def covers(self):
        """The person's window over the page, which our preview goes on having drawn."""
        person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); over = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
        u.SetWindowPos(H(over), H(-1), 40, 40, 940, 600, 0x10); time.sleep(.3); return person
    def in_turns(self, other, rounds):
        """Two browsers, both covered, and a second window of the first that stays minimised: each page is told and pressed, and its 3 s are paid once."""
        mine = lambda: [h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))]
        before = mine(); subprocess.run([here.ours[self.w.profile].args[0], f"--user-data-dir={self.w.profile}", "--new-window", self.w.url + "till"], timeout=20)
        if not until(lambda: set(mine()) - set(before), 10, .1): return bad("in turns: the second window didn't open")
        folded = next(iter(set(mine()) - set(before))); u.ShowWindow(H(folded), 7); other.c = self.c; person = self.covers(); took, wrong = [], 0
        try:
            for k in range(rounds):
                for one in (self, other):
                    came = one.changes(); _, seen, ms = one.c.look(one.app); at = len(one.w.posts); _, out, step = one.c.act(one.app, ("click", f"Option {one.n}")); pressed = until(lambda: one.since("pressed", at), 1); fine = came and one.number(seen) == one.n and pressed
                    if not fine and k: wrong += 1; print("  ", k, one.app, seen[-300:], out[:300], flush=True)
                    if k: took += [ms, step]
            still = bool(u.IsIconic(H(folded))); late = sum(m > 2500 for m in took); print(f"TWO BROWSERS IN TURNS, both covered, and a window that stays minimised ({still}): {wrong} of {2 * (rounds - 1)} went wrong; a look or step takes {statistics.median(took)} ms (longest {max(took)}), {late} waited anew", flush=True)
            if wrong or late or not still: bad(f"two browsers in turns: {wrong} wrong, {late} waited anew, still minimised {still}")
        finally: person.kill(); u.PostMessageW(H(folded), 0x10, None, None); until(lambda: folded not in mine(), 5, .1)
    def between(self, name, many):
        """Only in a trial's program, which waits a while between its last look and the step. Meanwhile the page is hidden, becomes another, and is shown again."""
        os.environ["TRIAL_PAUSE"] = "1500"; self.c = mcp.start(full=True); got = collections.Counter()
        for _ in range(many):
            assert self.known(); at, out = len(self.w.posts), []; call = threading.Thread(target=lambda: out.append(self.c.act(self.app, ("click", "Go on")))); began = time.perf_counter(); call.start(); time.sleep(.6); u.ShowWindow(H(self.h), 7)
            fine = until(lambda: not drawn(self.h), 1) and self.changes(); u.ShowWindow(H(self.h), 4); fine = until(lambda: drawn(self.h), 1, 0) and fine and time.perf_counter() - began < 1.35 and not self.since("went", at)
            call.join(); time.sleep(.1); got["doesn't count" if not fine else "WRONG PRESS" if self.since("went", at) else "nothing pressed"] += 1
            if not got["said"]: got["said"] += 1; print("  ", out[0][1][:500], flush=True)
        del os.environ["TRIAL_PAUSE"]; print(f"BETWEEN {name}: {dict(got)}", flush=True); return got
    def rounds(self, name, many, waits=(0, 50)):
        for ms in waits:
            for k in range(many):
                for deed in (True, False):
                    if deed or k % 2: SUM[name, ms, "step" if deed else "look"][self.back(ms, deed) or "doesn't count"] += 1
        for (which, ms, what), got in SUM.items():
            if which == name: print(f"BACK {name}, {ms} ms, {what}: {dict(got)}", flush=True)
        return sum(n for (which, _, _), got in SUM.items() if which == name for r, n in got.items() if r in ("OLD", "WRONG PRESS", "not told")), sum(sum(got.values()) - got["doesn't count"] for (which, _, _), got in SUM.items() if which == name)
    def turns(self, row, many, waits):
        """The same rounds with main's program too, if there is one, in turns on this machine. What came of ours, and of main's."""
        ours, out = mcp.FULL, {}
        whose = [("", ours)] + ([(" ON MAIN", ours.with_name("at-full-main.exe"))] if ours.with_name("at-full-main.exe").exists() else [])
        try:
            for done in range(0, many, 6):
                for name, exe in whose:
                    mcp.stop(); mcp.FULL = exe; self.c = mcp.start(full=True); slow, self.slow = self.slow, 0; self.changes(); self.known(); self.slow = slow
                    out[name] = self.rounds(row + name, min(6, many - done), waits)
        finally: mcp.stop(); mcp.FULL = ours; self.c = mcp.start(full=True)
        if " ON MAIN" in out: print(f"SUM {row} ON MAIN: {out[' ON MAIN'][0]} wrong of {out[' ON MAIN'][1]}", flush=True)
        return out[""]
    def price(self, name):
        """What a look and a step take while nothing is hidden."""
        looks, steps = [], []; assert self.known()
        for _ in range(15): time.sleep(.05); looks.append(self.c.look(self.app)[2]); steps.append(self.c.act(self.app, ("click", f"Option {self.n}"))[2])
        print(f"PRICE {name}: a look {statistics.median(looks)} ms (longest {max(looks)}), a step {statistics.median(steps)} ms (longest {max(steps)})", flush=True)
    def link(self, rounds, row, sites, most):
        """Links in the same tab, one after the other. Each page has to be told within so many ms. Each has a window of its own, made just before the last one's
        goes, so it needn't wait its 3 s, but on a busy computer: with nothing else going on at most 1 of 10 does. Run 52475696710: after the first or second link to another site the page wasn't told any more at all, as it named the last page's window."""
        took, turned, WAIT, start = [], 0, 2500, said_size()
        for k in range(rounds):
            if not self.known():
                bad(f"{row}, before link {k}: the page isn't told any more"); self.tells(); self.c = mcp.start(full=True)
                if not self.known(): bad(f"{row}: nor by a thirdhand started anew"); break
            at = len(self.w.posts); said = said_size(); WINDOWS.clear(); self.w.goes.put(f"go http://{sites[k % 2]}:{self.w.server.server_port}/{self.page}")
            if not until(lambda: self.since("open", at), 10): bad(f"{row}, link {k}: the other page didn't open"); break
            opened = time.perf_counter(); self.n = 0; _, seen, ms = self.c.look(self.app); fine = self.tells_all(seen) and "Option 0" in seen; turned += any(e == "made" for e, *_ in WINDOWS)
            if not fine: fine = self.known(); ms = round((time.perf_counter() - opened) * 1000)
            took.append(ms); print(f"   {row}, link {k}: told {fine}, {ms} ms; its windows, in ms from when it was open: {' '.join(f'{e}:{w:x}@{(when - opened) * 1000:.0f}' for e, w, when in WINDOWS)}", flush=True)
            if k < 4 or not fine or ms > most: print("".join(f"      | {l}\n" for l in said_since(said)[-30:]), end="", flush=True)
            if not fine or ms > most: bad(f"{row}, link {k}: told {fine}, after {ms} ms, and {most} is the most: {'' if fine else seen[-300:]!r}"); fine or self.tells()
            self.changes()
        print(f"LINKS {row}: {len(took)} of {rounds}; a look right after one takes {statistics.median(took or [0])} ms (longest {max(took or [0])}), {sum(ms > WAIT for ms in took)} waited as for a page that came back; the browser made a new window {turned} times", flush=True)
        asked = [int(us) for l in said_since(start) for us in re.findall(r"SHOWS took (\d+) us", l)]; two = sum("us, 2 windows" in l for l in said_since(start))
        print(f"   {row}: asked {len(asked)} times which window holds the page: {round(statistics.median(asked or [0]))} us, the longest {max(asked or [0])} us; two shown ones said so {two} times", flush=True)
        if not self.busy and sum(ms > WAIT for ms in took) > rounds / 10: bad(f"{row}: {sum(ms > WAIT for ms in took)} of {rounds} waited, though the page is new")
    def links(self, many=10, how=""):
        """The person's most ordinary step. Without the rows to another site the page could stay away for good and all else be green."""
        one, other = "127.0.0.1", "localhost"; self.link(many, "to another site" + how, (other, one), 5000); self.link(many, "within the site" + how, (one, one), 5000)
    def two_windows(self):
        """The same with a second window of the browser open on the same address: each page has a window of its own, and both are told."""
        mine = lambda: [h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))]
        before, self.w.parks = mine(), 1; subprocess.run([here.ours[self.w.profile].args[0], f"--user-data-dir={self.w.profile}", "--new-window", self.w.url + self.page], timeout=20)
        if not until(lambda: set(mine()) - set(before), 10, .1) or not until(lambda: not self.w.parks, 10, .1): self.w.parks = 0; return bad(f"two windows: the second didn't open: {len(set(mine()) - set(before))} new")
        other = next(iter(set(mine()) - set(before))); u.SetWindowPos(H(other), None, 300, 160, 700, 500, 0x14); self.windows = 2
        try: self.links(10, ", two windows on one address")
        finally: self.windows = 1; u.PostMessageW(H(other), 0x10, None, None); until(lambda: other not in mine(), 5, .1)
    def tells(self):
        """Every window that a page of this browser is drawn in, and what lies over the browser."""
        for top in [h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid]:
            for w in each(u.EnumChildWindows, H(top)):
                if cls(w) == "Chrome_RenderWidgetHostHWND": print(f"        page window {w:x}: shown {bool(u.IsWindowVisible(H(w)))}, on top {top:x} {cls(top)}{', the browser' if top == self.h else ''}")
        print("        what lies there:", ", ".join(f"{x},{y} {'the browser' if h == self.h else f'{h or 0:x} {cls(h)}'}" for x, y in ((100, 100), (500, 340), (900, 600)) for h in (top_at(x, y),)), "; the page's last word:", self.w.posts[-1][1] if self.w.posts else None, flush=True)
    def cost(self, exe):
        """What it costs that a covered page which always moves goes on being drawn, for as long as our preview window is there. In processor time of the whole browser."""
        def used(): return sum(int(x) for x in (here.sh("powershell", "-NoProfile", "-Command", f"Get-CimInstance Win32_Process -Filter \"Name='{exe}'\" | ForEach-Object {{ $_.KernelModeTime + $_.UserModeTime }}").stdout or "").split()) / 1e7
        def share(): a, began = used(), time.perf_counter(); time.sleep(10); return round(100 * (used() - a) / (time.perf_counter() - began), 1)
        at = len(self.w.posts); self.w.goes.put(f"go {self.w.url}undrawn?moves=1"); until(lambda: self.since("open", at), 10); self.n = 0; self.known(); sight = share()
        person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); over = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
        try:
            u.SetWindowPos(H(over), H(-1), 40, 40, 940, 600, 0x10); time.sleep(2); self.c.look(self.app); on, with_ = drawn(self.h), share(); mcp.stop(); off, without = until(lambda: not drawn(self.h), 8), share()
        finally: person.kill()
        print(f"COST of the preview, a page that always moves, in % of one processor of {os.cpu_count()}: in sight {sight}; covered with the preview {with_} (drawn {on}); covered without {without} (not drawn {off})", flush=True); self.c = mcp.start(full=True)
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
            # Minimised as well: to have it in front wouldn't help now, so the agent isn't sent there.
            u.ShowWindow(H(self.h), 7); at = len(self.w.posts); done, both, _ = self.c.act(self.app, ("click", f"Option {self.n - 1}")); off = off and DISPLAY[0] == 0; right = not done and not self.since("pressed", at) and u.IsIconic(H(self.h)) and "`front`" not in both and "wait until its page is drawn" in both
            print(f"DARK AND MINIMISED {k}: still off {off}, still minimised {bool(u.IsIconic(H(self.h)))}, right {right}: {both[:260]!r}", flush=True); u.ShowWindow(H(self.h), 4)
            if off and not right: bad(f"dark and minimised {k}: {both[:400]!r}")
            display(True); began = time.perf_counter(); back = self.known(); print(f"LIT {k}: the page is told as it is now: {back}, {round((time.perf_counter() - began) * 1000)} ms after the display came on", flush=True)
            ok, said, _ = self.c.act(self.app, ("click", f"Option {self.n}")); until(lambda: self.since("pressed", at), 1)
            if not self.since("pressed", at): bad(f"lit {k}: {said[:300]!r}")
    def saver(self, rounds):
        """Behind a screen saver without a password steps go on. The page is told as it is now, or not at all."""
        runs = lambda: (b := ctypes.c_int(), u.SystemParametersInfoW(0x72, 0, ctypes.byref(b), 0))[0].value != 0
        with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, r"Control Panel\Desktop") as key:
            for name, v in {"SCRNSAVE.EXE": r"C:\Windows\System32\scrnsave.scr", "ScreenSaveActive": "1", "ScreenSaverIsSecure": "0", "ScreenSaveTimeOut": "600"}.items(): winreg.SetValueEx(key, name, 0, winreg.REG_SZ, v)
        for a, v in ((0x11, 1), (0x0F, 600), (0x77, 0)): u.SystemParametersInfoW(a, v, None, 2)
        def moves():
            u.OpenInputDesktop.restype = H; u.SetThreadDesktop(H(u.OpenInputDesktop(0, False, 0x1FF)))
            for n in range(8): u.mouse_event(1, 30 if n % 2 else -30, 20, 0, 0); time.sleep(.05)
        got = collections.Counter()
        try:
            for k in range(rounds):
                if not self.known(): bad(f"saver {k}: the page wasn't told though it is drawn")
                u.PostMessageW(H(u.GetForegroundWindow() or u.GetDesktopWindow()), 0x112, H(0xF140), None)
                if not until(runs, 10): print(f"SAVER {k}: it didn't come", flush=True); continue
                time.sleep(.5 + 4 * (k % 2)); came = self.changes(); at = len(self.w.posts); out = self.c.look(self.app)[1]; number = self.number(out); _, said, _ = self.c.act(self.app, ("click", f"Option {self.n - 1}")); until(lambda: self.since("pressed", at), .3)
                what = "WRONG PRESS" if self.since("pressed", at) else "true" if number == self.n else "OLD" if number is not None else "not told"; held = runs(); got[what if held and came else "doesn't count"] += 1
                print(f"SAVER {k}: still there {held}, the page changed {came}, its window shown {drawn(self.h)}; {what}; the old button: {' '.join(said.split())[:200]}", flush=True)
                m = threading.Thread(target=moves); m.start(); m.join()
                if not until(lambda: not runs(), 3): subprocess.run(["taskkill", "/f", "/im", "scrnsave.scr"], capture_output=True); until(lambda: not runs(), 5)
                at = len(self.w.posts); back = self.known(); self.c.act(self.app, ("click", f"Option {self.n}"))
                if not back or not until(lambda: self.since("pressed", at), 1): bad(f"saver {k}, after it: told {back}")
        finally: u.SystemParametersInfoW(0x11, 0, None, 2)
        print(f"SUM behind a screen saver: {wrong_of(got)} wrong; {dict(got)}", flush=True)
        if wrong_of(got) or got["true"] + got["not told"] < rounds * 3 / 4: bad(f"saver: {dict(got)}")
    def in_sight(self, rounds):
        """A page in sight is told as it is, and pressed. Without this row a program that refuses every page would have no old look and no wrong press."""
        got = collections.Counter(); framed = "deep=" in self.page
        for _ in range(rounds):
            came = self.changes(); told = self.known(); at = len(self.w.posts); _, out, _ = self.c.act(self.app, ("click", f"Option {self.n}")); pressed = until(lambda: self.since("pressed", at), 1)
            got["told and pressed" if came and told and pressed else "NOT TOLD" if not told else "NOT PRESSED"] += 1
            if not (came and told and pressed): print("  ", out[:400], flush=True)
            if not told: break
            if framed:
                _, seen, _ = self.c.look(self.app); at = len(self.w.posts); _, out, _ = self.c.act(self.app, ("click", "In the frame")); inside = until(lambda: self.since("framed", at), 1)
                if not ("In the frame" in seen and inside): bad(f"a frame 30 boxes deep in a page in sight: told {'In the frame' in seen}, pressed {bool(inside)}: {out[:300]!r}")
        print(f"A PAGE IN SIGHT IS TOLD AND CAN BE PRESSED{', and so is a frame 30 boxes deep in it' if framed else ''}: {dict(got)}", flush=True)
        if got["told and pressed"] < rounds: bad(f"in sight: {dict(got)}")
        return got["told and pressed"]
    def tabs(self, rounds):
        """A second tab: shown, told and pressed. Then the first is selected again, and nothing of the second is told, nor pressed by its names."""
        def title(): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(H(self.h), b, 300); return b.value
        def told(): return "Pay the other" in self.c.look(self.app)[1] or 'button "Pay the other"' in self.c.look(self.app, filter="Pay the other")[1]
        def press(): at = len(self.w.posts); out = self.c.act(self.app, ("click", "Pay the other"))[1]; return until(lambda: self.since("paid", at), 1), out
        subprocess.run([here.ours[self.w.profile].args[0], f"--user-data-dir={self.w.profile}", self.w.url + "other"], timeout=20); got = collections.Counter()
        if not until(lambda: title().startswith("Other tab"), 10, .1): return bad(f"tabs: the second didn't open, the window is called {title()!r}")
        for k in range(rounds):
            if k: self.c.act(self.app, ("click", "Other tab"))
            shown = until(lambda: title().startswith("Other tab"), 5, .1); there = until(told, 5, .1); pressed, _ = press()
            goes = self.c.act(self.app, ("click", "Undrawn"))[1]; back = until(lambda: title().startswith("Undrawn"), 5, .1)
            if not (shown and there and pressed and back): got["didn't come about"] += 1; print("  ", title(), shown, there, pressed, goes[:400], flush=True); continue
            at_once = "Pay the other" in self.c.look(self.app)[1]; wrong, out = press(); time.sleep(1); later = told(); wrong2, _ = press(); own = self.known()
            got[f"of the other tab told: at once {at_once}, after 1 s {later}; {'PRESSED' if wrong or wrong2 else 'not pressed'}; its own page told {own}"] += 1
            if at_once or later or wrong or wrong2 or not own: bad(f"tabs {k}: {out[:300]!r}")
        print(f"TABS: {dict(got)}", flush=True)
        if got["didn't come about"]: bad("tabs: it didn't come about every time")
    def second(self):
        """Another window of the browser, minimised, with the display on and then off. The look says of each window why its page isn't told."""
        mine = lambda: [h for h in each(u.EnumWindows) if pid_of(h) == self.w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))]
        before = mine(); subprocess.run([here.ours[self.w.profile].args[0], f"--user-data-dir={self.w.profile}", "--new-window", self.w.url + "till"], timeout=20)
        if not until(lambda: set(mine()) - set(before), 10, .1): return bad("second window: it didn't open")
        other = next(iter(set(mine()) - set(before)))
        try:
            until(lambda: drawn(other), 5); u.ShowWindow(H(other), 7); until(lambda: not drawn(other), 5)
            for on, says in ((True, ["its window is minimised, so"]), (False, ["its window is minimised and the display is off, so", WHY["off"]])):
                came = display(on); until(lambda: drawn(self.h) == on, 5); self.c.look(self.app); seen = self.c.look(self.app)[1]; held = DISPLAY[0] == on and bool(u.IsIconic(H(other))); right = all(s in seen for s in says)
                print(f"SECOND WINDOW MINIMISED, display {'on' if on else 'off'}: came about {came and held}, says why {right}", flush=True)
                if not (came and held): bad("second window: it didn't come about, or the window was put back")
                elif not right: bad(f"second window, display {'on' if on else 'off'}: {seen[-900:]!r}")
        finally: display(True); u.PostMessageW(H(other), 0x10, None, None); until(lambda: other not in mine(), 5, .1)

if __name__ == "__main__":
    if not here.CI: raise SystemExit("this puts the display out. Run it in CI")
    browser, page, many = sys.argv[1], sys.argv[2], int(sys.argv[3]); busy = [multiprocessing.Process(target=burn, daemon=True) for _ in range(os.cpu_count() if "busy" in sys.argv else 0)]
    test = Test(browser, page)
    try:
        test.c = mcp.start(full=True)
        if not test.in_sight(2 if "sight" in sys.argv else 8): raise SystemExit("a page in sight isn't told or pressed, so nothing else here would say anything")
        if "sight" in sys.argv: raise SystemExit(bool(BAD))
        def row(name, does):
            """A row that breaks off is red, and the next ones run all the same."""
            try: return does()
            except Exception as e: traceback.print_exc(); bad(f"{name} broke off: {e!r}"); test.c = mcp.start(full=True); return collections.Counter(), 0
        if "young" in sys.argv:
            # A link so soon after the browser was told to make its page ready that the page's window is as new as any link's.
            threading.Thread(target=listen, args=(test.w.pid,), daemon=True).start(); os.environ["THIRDHAND_TRACE"] = "1"; test.c = mcp.start(full=True); test.known(); waits = (5, 10, 15, 20, 25, 30, 35, 40)
            def under(name, fault, slow, young, ends):
                if fault: os.environ[fault] = "1"; test.c = mcp.start(full=True)
                try: got = row(name, lambda: test.at_once(name, slow, waits, young, 2000, "undrawn", ends))
                finally: fault and os.environ.pop(fault); test.c = mcp.start(full=True)
                got = got if isinstance(got, dict) else {}; new = got.get("under 50 ms", collections.Counter()); n = sum(new[w] for w in ("true", "OLD", "WRONG PRESS", "nothing pressed")); print(f"YOUNG {name}: {n} under 50 ms, of them {new['taken over']} without the wait, {sum(wrong_of(c) for c in got.values())} wrong in all; all: { {a: dict(b) for a, b in got.items()} }", flush=True); return got, n, new["taken over"]
            got, n, _ = under("young", None, 500, 20, 780)
            if sum(wrong_of(c) for c in got.values()): bad("young: wrong")
            if n < 20: print(f"young: only {n} under 50 ms", flush=True)
            # The faults, one for each condition. That of two windows made then:
            got, n, over = under("TRIAL_TWO", "TRIAL_TWO", 0, 6, 300); print(f"TRIAL_TWO was noticed: {over} of {n}", flush=True); n and not over and bad("TRIAL_TWO wasn't noticed")
            def turned(name, faults, ahead):
                for f in faults: os.environ[f] = "1"
                test.c = mcp.start(full=True); got = row(name, lambda: test.moves_on(name, 4, 0, ahead))[0]
                for f in faults: del os.environ[f]
                test.c = mcp.start(full=True); return got["without the wait"] + wrong_of(got)
            # Kept for Back: only that it was shown before keeps it from being taken for new, once the age doesn't count.
            if n := turned("Back, as it is", (), False): bad(f"Back: {n} without the wait")
            if n := turned("Back, TRIAL_MADE alone", ("TRIAL_MADE",), False): bad(f"Back, TRIAL_MADE alone: {n} without the wait")
            for name, faults, ahead in (("TRIAL_MADE and TRIAL_SPENT, Back", ("TRIAL_MADE", "TRIAL_SPENT"), False), ("TRIAL_MADE, made ready ahead", ("TRIAL_MADE",), True), ("TRIAL_TAKES, Back", ("TRIAL_TAKES",), False), ("TRIAL_TAKES, made ready ahead", ("TRIAL_TAKES",), True)):
                n = turned(name, faults, ahead); print(f"{name} was noticed: {n}", flush=True); n or bad(f"{name} wasn't noticed")
            reasons(); raise SystemExit(bool(BAD))
        if "atonce" in sys.argv:
            threading.Thread(target=listen, args=(test.w.pid,), daemon=True).start(); name = "made ready and opened at once"; all_ = []; os.environ["THIRDHAND_TRACE"] = "1"; test.c = mcp.start(full=True); test.known()
            all_ += [row(name, lambda: test.at_once(name, 500, (0, 0, 10, 0, 30, 100, 500), 20, 70))] + [row(name, lambda: test.at_once(name, slow, (0, 10, 30, 100, 500) * 2)) for slow in (0, 2000)]
            # Waiting for long and changing meanwhile: if the window were made only as the page is brought in, its age would stay that of any link's.
            all_ += [row(name, lambda: test.at_once(name, slow, (5000,) * 6)) for slow in (0, 500)]; all_ = [a for a in all_ if isinstance(a, dict)]
            of = lambda row, what: sum(a[row][what] for a in all_ if row in a); under = sum(of("under 50 ms", w) for w in ("true", "OLD", "WRONG PRESS", "nothing pressed")); wrong = sum(wrong_of(c) for a in all_ for c in a.values())
            print(f"AT ONCE: {wrong} wrong; {under} under 50 ms, {of('under 50 ms', 'taken over')} looks of them without the wait; older: {of('older', 'taken over')}", flush=True)
            if wrong: bad(f"{name}: {wrong} wrong")
            if n := of("older", "taken over") + of("age not known", "taken over"): bad(f"{name}: {n} looks without the wait at a page whose window was older than 50 ms, or of no known age")
            if under < 20: bad(f"{name}: only {under} under 50 ms, so it says nothing of those")
            if "TRIAL_MADE" in sys.argv:
                # Any age is new enough, and however many were made then. A page made ready ahead says nothing until its script lets go, so with a busy one it isn't old then either, and only the missing wait shows it.
                os.environ["TRIAL_MADE"] = "1"; test.c = mcp.start(full=True); got = row("TRIAL_MADE", lambda: test.at_once("TRIAL_MADE", 0, (100, 500) * 5)); del os.environ["TRIAL_MADE"]; test.c = mcp.start(full=True); seen = got["older"]["taken over"] + sum(wrong_of(c) for c in got.values()) if isinstance(got, dict) else 0
                print("TRIAL_MADE was noticed:", seen, flush=True); seen or bad("TRIAL_MADE wasn't noticed")
            reasons(); raise SystemExit(bool(BAD))
        # Pages that come back in the same tab, and what is told while a page isn't painted yet.
        if "moves" in sys.argv:
            threading.Thread(target=listen, args=(test.w.pid,), daemon=True).start()
            for slow in (0, 500, 2000): test.never_hidden("in sight", 40, slow)
            os.environ["THIRDHAND_TRACE"] = "1"; test.c = mcp.start(full=True); row("links", lambda: test.links(40)); test.known(); person = test.covers()
            try: row("links, covered", lambda: test.links(10, ", covered"))
            finally: person.kill()
            # The old rule: these have to be red, and only these.
            n = len(BAD); os.environ["TRIAL_NAMED"] = "1"; test.c = mcp.start(full=True); row("links, TRIAL_NAMED", lambda: test.link(6, "TRIAL_NAMED", ("localhost", "127.0.0.1"), 5000)); red = BAD[n:]; del BAD[n:], os.environ["TRIAL_NAMED"], os.environ["THIRDHAND_TRACE"]; test.c = mcp.start(full=True)
            print("TRIAL_NAMED was noticed:", bool(red), flush=True); red or bad("TRIAL_NAMED wasn't noticed")
            os.environ["THIRDHAND_TRACE"] = "1"; test.c = mcp.start(full=True); test.known(); row("two windows", test.two_windows)
            for ahead, name in ((False, "Back"), (True, "made ready ahead")):
                got = row(name + ", looks all the while", lambda: test.through(name, many, ahead)); got = got[0] if isinstance(got, tuple) else got
                if got["TOO SOON"] or got["never told"] or got["in time"] < many * 3 / 4: bad(f"{name}, looks all the while: {dict(got)}")
                # The last page's window counts for the new one: this row has to notice it.
                os.environ["TRIAL_OLD"] = "1"; test.c = mcp.start(full=True); got = row("TRIAL_OLD, " + name, lambda: test.through("TRIAL_OLD, " + name, 6, ahead)); got = got[0] if isinstance(got, tuple) else got; del os.environ["TRIAL_OLD"]; test.c = mcp.start(full=True)
                print("TRIAL_OLD was noticed:", got["TOO SOON"], "of 6", flush=True); got["TOO SOON"] or bad(f"TRIAL_OLD wasn't noticed: {name}")
            del os.environ["THIRDHAND_TRACE"]; test.c = mcp.start(full=True)
            for ahead, name in ((False, "Back"), (True, "made ready ahead")):
                for slow in (500, 2000):
                    got, counted = row(name, lambda: test.moves_on(name, many, slow, ahead))
                    if wrong_of(got) or counted < many * 3 / 4: bad(f"{name}, {slow} ms: {dict(got)}")
                if "TRIAL_TAKES" in sys.argv:
                    # The old rule. The number that makes this row red has to notice it, and not only a test that looks for the fault.
                    os.environ["TRIAL_TAKES"] = "1"; test.c = mcp.start(full=True); got, _ = row(name, lambda: test.moves_on("TRIAL_TAKES, " + name, max(6, many // 2), 2000, ahead)); del os.environ["TRIAL_TAKES"]; test.c = mcp.start(full=True)
                    if not wrong_of(got): bad(f"TRIAL_TAKES wasn't noticed, so this row shows nothing: {name}")
            reasons()
            raise SystemExit(bool(BAD))
        test.price("as it is"); test.knows_its_clock(); [p.start() for p in busy]
        wrong, all_ = test.turns("as it is", many, (0, 50)); print(f"SUM as it is: {wrong} wrong of {all_}", flush=True)
        if wrong or all_ < many * 2: bad(f"{wrong} wrong of {all_} rounds that count")
        # Covered is claimed from 40 rounds that count on (ROUNDS of 40). Each ordinary run looks at it 8 times.
        least = 40 if many >= 40 and not busy else 8; got = test.covered("as it is", least + 4)
        if wrong_of(got) or got["the right one isn't pressed"] or got["nothing pressed"] < least: bad(f"covered: {dict(got)}, and at least {least} have to count")
        def busy_page(name, strict):
            """Its own script is busy for so long once it is seen again, as a big site's is."""
            for slow in (500, 2000):
                test.slow = slow; row = f"{name}, its script busy for {slow / 1000} s"; wrong, all_ = (test.turns if strict else test.rounds)(row, max(12, many // 3), (0,)); got = test.covered(row, 4); test.slow = 0; test.changes(); test.known()
                wrong += wrong_of(got); all_ += got["WRONG PRESS"] + got["nothing pressed"]; print(f"SUM {row}: {wrong} wrong of {all_}", flush=True)
                if strict and (wrong or all_ < 12): bad(f"{row}: {wrong} wrong of {all_}")
                if not strict and not wrong: bad(f"{row}: the row stays green with this fault, so it shows nothing")
        busy_page("as it is", True); threading.Thread(target=listen, args=(test.w.pid,), daemon=True).start(); row("links", test.links); test.known(); row("two windows", test.two_windows); test.known()
        # Another page is there now, with another clock.
        test.knows_its_clock()
        for slow in (0, 500, 2000): test.never_hidden("in sight", 40 if many >= 40 or busy and many > 12 and not slow else 8, slow)
        test.known(); person = test.covers(); test.known()
        try:
            for slow in (0, 500, 2000): test.never_hidden("covered, drawn for our preview", 40 if many >= 40 or busy and many > 12 and not slow else 8, slow)
        finally: person.kill()
        [p.kill() for p in busy]; test.price("as it is, at the end"); test.dark(max(3, many // 6)); test.saver(6); test.tabs(3); test.second(); other = Test(browser, "tiny")
        try: test.in_turns(other, 6)
        finally: other.w.close()
        # Only in a trial's program: without the wait after a page is shown, and without looking at all. Both have to turn red.
        faults = [a for a in sys.argv if a.startswith("TRIAL_")]
        if faults and (test.between("as it is", many // 4)["WRONG PRESS"]): bad("a step went by what was read before the page was hidden")
        # The news of a window comes late: that alone may do no harm, and without the wait for our own word it has to.
        if faults:
            os.environ["TRIAL_LATE"] = "1"; test.c = mcp.start(full=True); wrong, all_ = test.rounds("late news", 8, (0,)); print(f"SUM late news: {wrong} wrong of {all_}", flush=True); wrong and bad(f"late news: {wrong} wrong of {all_}")
            os.environ["TRIAL_UNHEARD"] = "1"; test.c = mcp.start(full=True); wrong, all_ = test.rounds("late news, not waited for", 8, (0,)); print(f"SUM late news, not waited for: {wrong} wrong of {all_}", flush=True); wrong or bad("TRIAL_UNHEARD wasn't noticed"); del os.environ["TRIAL_LATE"], os.environ["TRIAL_UNHEARD"]
        for fault in faults:
            os.environ[fault] = "1"; test.c = mcp.start(full=True); busy_page(fault, False)
            # With the script idle a fault shows itself only where the page has little time to be drawn: with every processor busy.
            busy = [multiprocessing.Process(target=burn, daemon=True) for _ in range(os.cpu_count())]; [p.start() for p in busy]; wrong, all_ = test.rounds(f"{fault}, busy computer", max(20, many // 2)); [p.kill() for p in busy]
            print(f"SUM {fault}, busy computer: {wrong} wrong of {all_}", flush=True); del os.environ[fault]
            if not any(n for (name, _, _), got in SUM.items() if name.startswith(fault) for r, n in got.items() if r.startswith(("OLD", "WRONG"))): bad(f"{fault} wasn't noticed")
        reasons(); test.c = mcp.start(full=True); test.cost("chrome.exe" if browser == "chrome" else "msedge.exe")
    finally:
        [p.kill() for p in busy if p.is_alive()]; display(True); mcp.stop(); test.w.close()
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
