"""Is there a sign that a page has answered since a look began? A page changes while it isn't drawn; then an agent looks, or presses its button by the old name.
thirdhand asks what lies at a bare place of the page, until the browser says "the page itself" of a small thing too, and then of the small thing until it says so no more: that
answer the page has to give. Without it nothing of the page is told. Printed beside it: when the page's script let go. An answer before that would prove nothing.

  sign.py chrome|edge KIND:ROUNDS...      half of them looks and half steps. plain-KIND is the same without asking the page, and has to go wrong
     missed    covered, and thirdhand's preview window never comes: the page is never drawn         unlit    the display is off
     slow, slower, forever   covered, brought back by thirdhand, and then busy for 0.5 s, 2 s, 12 s
     back      the person takes their window away, and the look comes at once; busy for 0.5 s        mouse    the same while the mouse goes over it and another program asks what lies there
     big       3,000 lines, and every core busy      overlay   something of the page's lies over all of it      churn   it changes its title and content all the time, and is busy for 0.5 s
     frame     the button is in a frame of another website, and that one is busy for 0.5 s           frame-missed, frame-unlit
     gaveup    busy for 2 s, a look that gives up after 1 s, and another at once      noarm   planted: the first half of the proof left out
     many, many-missed   3,000 lines all change, and the last one is read      moves   what was at the top of the page has moved
     frame-other   the frame is busy, the page around it free, and another program asks at that page's heading; -old   planted: the proof for a page used for a frame
     frame-scroll   the frame is busy and the page around it scrolls for 3 s; -loose   planted: nobody looks whether the small thing still lies there
     slower-fast   planted: asked every few ms all the time
     covered   a drawn, busy page is covered 0.3 s after it is asked      leftover   an answer comes late and the page changes again; -one   planted
     idle      nothing is hidden: what the proof takes
     sites     well-known websites as they are: how often there is no bare place, or nothing small
"""
import collections, ctypes, json, os, pathlib, random, re, statistics, subprocess, sys, threading, time
from ctypes import wintypes as t
sys.path[:0] = [str(pathlib.Path(__file__).parent / "web")]
import here, mcp, session
from web import Web
if not here.CI: raise SystemExit("this puts the display out. Run it in CI")
u, H = ctypes.windll.user32, ctypes.c_void_p; EACH = ctypes.WINFUNCTYPE(ctypes.c_int, H, H); BROWSER = sys.argv[1]; EXE = {} if BROWSER == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"}
PROGRAM = pathlib.Path(os.environ["ProgramFiles"], "Google/Chrome/Application/chrome.exe") if BROWSER == "chrome" else pathlib.Path(os.environ["ProgramFiles(x86)"], EXE["browser"])
SITES = "en.wikipedia.org/wiki/Cat github.com/rust-lang/rust www.bbc.com/news www.google.com/search?q=cat www.amazon.com www.youtube.com www.reddit.com stackoverflow.com/questions developer.mozilla.org/en-US/ news.ycombinator.com www.microsoft.com docs.python.org/3/ www.apple.com www.nytimes.com www.booking.com www.ebay.com maps.google.com www.openstreetmap.org www.figma.com www.linkedin.com".split()
def cls(h): b = ctypes.create_unicode_buffer(100); u.GetClassNameW(H(h), b, 100); return b.value
def pid_of(h): p = t.DWORD(); u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return p.value
def every(walk, *of):
    got = []; walk(*of, EACH(lambda h, _: bool(got.append(h)) or True), None); return got
def shown(h): return any(cls(c) == "Chrome_RenderWidgetHostHWND" and u.IsWindowVisible(H(c)) for c in every(u.EnumChildWindows, H(h)))
def until(so, seconds, every=.01):
    end = time.time() + seconds
    while not so() and time.time() < end: every and time.sleep(every)
    return bool(so())
person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); THEIRS = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
def cover(on): u.ShowWindow(H(THEIRS), 3 if on else 7)
class Mouse:
    """The person's mouse goes over the page, and another program asks Windows what lies there."""
    def __init__(self, heading=False): self.on, self.asked, self.heading = True, 0, heading; self.t = threading.Thread(target=self.run, daemon=True); self.t.start()
    def run(self):
        ole = ctypes.windll.oleacc; ctypes.windll.ole32.CoInitializeEx(None, 0)
        while self.on:
            # Half of it where the page's heading, line and button begin, which is where thirdhand asks too.
            at = t.POINT(random.randrange(86, 120), random.randrange(172, 198)) if self.heading else t.POINT(random.randrange(86, 94), random.randrange(140, 340)) if random.random() < .5 else t.POINT(random.randrange(80, 800), random.randrange(180, 560)); u.SetCursorPos(at.x, at.y); got, var = H(), (ctypes.c_byte * 24)()
            if not ole.AccessibleObjectFromPoint(at, ctypes.byref(got), ctypes.byref(var)) and got: self.asked += 1; ctypes.WINFUNCTYPE(ctypes.c_ulong, H)(ctypes.cast(ctypes.cast(got, ctypes.POINTER(H))[0], ctypes.POINTER(H))[2])(got)
            time.sleep(.003)
    def end(self): self.on = False; self.t.join(3); return self.asked
KINDS = {  # the page, thirdhand's own trial switch, how it is hidden, the button that changes
    "missed": ("", "MISSED", "cover", ""), "unlit": ("", "", "dark", ""), "slow": ("slow=500", "SOON", "cover", ""), "slower": ("slow=2000", "SOON", "cover", ""), "forever": ("slow=12000", "SOON", "cover", ""),
    "back": ("slow=500", "MISSED", "back", ""), "mouse": ("slow=500", "MISSED", "back", ""), "big": ("lines=3000", "SOON", "cover", ""), "overlay": ("overlay", "MISSED", "cover", ""), "churn": ("churn&slow=500", "SOON", "cover", ""),
    "gaveup": ("slow=2000", "SOON", "cover", ""), "noarm": ("slow=500", "SOON", "cover", ""), "many": ("many=3000", "SOON", "cover", ""), "many-missed": ("many=3000", "MISSED", "cover", ""), "moves": ("moves&slow=500", "SOON", "cover", ""), "fails": ("slow=500", "SOON", "cover", ""), "slower-fast": ("slow=2000", "SOON", "cover", ""),
    "frame": ("frame=PORT&islow=500", "SOON", "cover", "Inner "), "frame-other": ("frame=PORT&islow=500", "MISSED", "back", "Inner "), "frame-scroll": ("frame=PORT&islow=500&scrolls", "SOON", "cover", "Inner "), "frame-scroll-loose": ("frame=PORT&islow=500&scrolls", "SOON", "cover", "Inner "), "frame-other-old": ("frame=PORT&islow=500", "MISSED", "back", "Inner "), "frame-missed": ("frame=PORT", "MISSED", "cover", "Inner "), "frame-unlit": ("frame=PORT", "", "dark", "Inner ")}
LOG, SUM = here.OUT / "sign.log", {}
def proofs(since): return [l for l in (LOG.read_text("utf-8").splitlines() if LOG.exists() else []) if float(re.match(r"from=([\d.]+)", l)[1]) >= since - .002]
def start(switch, asks, **more):
    for k in [k for k in os.environ if k.startswith("TRIAL_")]: del os.environ[k]
    if switch: os.environ["TRIAL_" + switch] = "1"
    if asks: os.environ.update(TRIAL_HIT="1", TRIAL_SURE="1", TRIAL_HIT_LOG=str(LOG), **more)
    return mcp.start(full=True)
FELT, DROPS, PORTS = collections.Counter(), {}, [18470]  # a row's port stays taken after it
def idle(rounds):
    """What it takes while nothing is hidden, and with and without it."""
    cover(False); w = Web("sign", **EXE); app = str(w.pid); all_ = {}
    try:
        for asks in (False, True):
            c = start("", asks); until(lambda: "Number 0" in c.look(app)[1], 20, .1); t0 = time.time(); took = []
            for _ in range(rounds): time.sleep(.06); took.append(c.look(app)[2])
            all_[asks] = took
        proof = [int(m[1]) for l in proofs(t0) if (m := re.search(r"PROVEN took (\d+)", l))]
        line = f"looks without {statistics.median(all_[False])} ms (longest {max(all_[False])}), with {statistics.median(all_[True])} (longest {max(all_[True])}); the proof itself {len(proof)} of {rounds}, median {statistics.median(proof or [0])}, 95 of 100 within {sorted(proof or [0])[int(.95 * (len(proof or [0]) - 1))]}, longest {max(proof or [0])}; asked {collections.Counter(m[1] for l in proofs(t0) for m in re.finditer(r'asked (\d+)', l)).most_common(6)}, needed {collections.Counter(m[1] for l in proofs(t0) for m in re.finditer(r'switches (\d of \d)', l)).most_common(4)}"
        SUM["idle"] = line + " | | | "; print("SUM", BROWSER, "idle", line, flush=True)
    finally: mcp.stop(); w.close()
def kind(name, rounds):
    plain = name.startswith("plain-"); base = name.removeprefix("plain-"); page, switch, how, I = KINDS[base]; got = {d: collections.Counter() for d in ("look", "step")}; true_after, gaps, early = [], [], 0; c = None
    cover(False); time.sleep(.3); FR = []
    class Site(Web):  # its own port has to be in the address
        def __init__(self): super().__init__("sign?" + page, **EXE)
    if "PORT" in page:
        import http.server; PORTS[0] += 1; port = PORTS[0]; real = http.server.ThreadingHTTPServer.__init__; http.server.ThreadingHTTPServer.__init__ = lambda s, at, h: real(s, (at[0], port), h); page = page.replace("PORT", str(port))
        try: w = Site()
        finally: http.server.ThreadingHTTPServer.__init__ = real
    else: w = Site()
    h = next(h for h in every(u.EnumWindows) if pid_of(h) == w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))); u.SetWindowPos(H(h), None, 60, 60, 900, 560, 0x14); app, n = str(w.pid), 0
    burn = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(os.cpu_count())] if base == "big" else []
    def numbers(out): return tuple(int(m[1]) if (m := re.search(p, out)) else None for p in ((r"\bNumber (\d+)", r"Inner number (\d+)") if I else (r"\bNumber (\d+)",)))
    def last(out): m = re.search(r"Line 2999 is (\d+)", out); return (int(m[1]) if m else None,)
    def all_said(what, since): return [[s for _, s in posts[at:] if s["what"] == what] for posts, at in zip((w.posts, w.posts2) if I else (w.posts,), since)]
    try:
        c = start(switch, not plain, **({"TRIAL_GIVES_UP": "1000"} if base == "gaveup" else {"TRIAL_NOARM": "1"} if base == "noarm" else {"TRIAL_FAILS": "1"} if base == "fails" else {"TRIAL_FAST": "1"} if base == "slower-fast" else {"TRIAL_FRAME_OLD": "1"} if base == "frame-other-old" else {"TRIAL_LOOSE": "1"} if base == "frame-scroll-loose" else {}))
        for k in range(rounds):
            if sum(g["never known"] for g in got.values()) == k == 3: print(f"FAILED {name}: the page is never known, so the row is left out", flush=True); break
            deed = "step" if k % 2 else "look"; want = (n, n) if I else (n,)
            if how == "dark" and session.SCREEN["now"] == "off": session.screen_on()
            cover(False)
            if not until(lambda: numbers(c.look(app)[1]) == want, 40, .1) and base != "overlay": got[deed]["never known"] += 1; print(f"ROUND {name} {k}: not known: {proofs(time.time() - 3)[-1:]}", flush=True); continue
            cover(True) if how != "dark" else session.screen_off()
            if not until(lambda: not shown(h), 10): got[deed]["it stayed drawn"] += 1; continue
            time.sleep(3.5 if switch == "SOON" else .5); since = (len(w.posts), len(w.posts2)); n += 1; w.goes.put(str(n)); I and w.goes2.put(str(n))
            if not until(lambda: all(all_said("changed", since)), 20): got[deed]["the page didn't change"] += 1; continue
            time.sleep(random.uniform(.3, .9)); hidden = not shown(h); mouse = Mouse(base != "mouse") if base == "mouse" or base.startswith("frame-other") else None
            if mouse: time.sleep(.2)
            if how == "back": cover(False); until(lambda: shown(h), 3, 0)
            t0, looks, asked = time.time(), [], 0; target = f"{I}option {n - 1}".capitalize()
            if deed == "step": out = c.act(app, ("click", target))[1]; until(lambda: any(all_said("pressed", since)), .3); first = "WRONG PRESS" if any(all_said("pressed", since)) else "nothing pressed"
            limit = {"forever": 6, "overlay": 6}.get(base, 25)
            while time.time() - t0 < limit:
                a = time.time(); r = numbers(c.look(app)[1]) if not base.startswith("many") or len(looks) % 2 == 0 else last(c.look(app, filter="Line 2999 is")[1]); looks.append((round((a - t0) * 1000), round((time.time() - t0) * 1000), r))
                if all(x == n for x in r) and (not base.startswith("many") or len(looks) > 1): break
                time.sleep(.02)
            olds = [l for l in looks if any(x is not None and x < n for x in l[2])]
            if deed == "look": first = "OLD" if olds else f"true at look {1 + next(i for i, l in enumerate(looks) if l[2][0] is not None)}" if any(l[2][0] is not None for l in looks) else "never told"
            elif olds: first += ", then an OLD look"
            if all(x == n for x in looks[-1][2]): true_after.append(looks[-1][1])
            asked = mouse.end() if mouse else 0; felt = {}; time.sleep(.2); seen, free = all_said("seen", since), all_said("free", since); lines = proofs(t0); FR += [(int(a), int(b)) for l in lines for a, b in re.findall(r"dropped (\d+), on a bare part (\d+)", l)]
            # The page itself is proven before " / FRAME", the one in its frame after.
            ends = []
            for part, (s, f) in enumerate(zip(seen, free)):
                s = [x["at"] for x in s if x["seen"] == "visible"]; mine = [float(m[1]) for l in lines for i, half in enumerate(l.split(" / FRAME")) if min(i, 1) == part for m in re.finditer(r"PROVEN[^/]*?at=([\d.]+)", half)]
                if s and f: ends.append((round((s[0] - t0) * 1000), round((f[0]["at"] - t0) * 1000), [round((m - t0) * 1000) for m in mine[:4]])); before = [m for m in mine if s[0] + .002 < m < f[0]["at"] - .002]; early += bool(before); gaps.extend((m - f[0]["at"]) * 1000 for m in mine[:1])
                if s and not f and mine and max(mine) > s[0] + .05: early += base == "forever"
            if not mouse and deed == "look": w.goes.put(str(n)); at_ = len(w.posts); until(lambda: any(s["what"] == "changed" for _, s in w.posts[at_:]), 14 if base == "forever" else 4); was, now = [next((s["felt"] for _, s in reversed(part) if "felt" in s), {}) for part in (w.posts[:since[0]], w.posts)]; felt = {k: v - was.get(k, 0) for k, v in now.items() if v != was.get(k, 0)}; FELT.update(felt)
            fine = hidden and (how != "dark" or session.SCREEN["now"] == "off"); got[deed][first if fine else "doesn't count"] += 1
            print(f"ROUND {name} {k} {deed} | counts {fine} | {first} | looks (begun, ended, what) {looks[:4]}{'...' if len(looks) > 4 else ''} | each page's script (seen, let go, proofs), ms: {ends} | the page felt {felt} | {f'others asked {asked} times | ' if mouse else ''}{[l[22:420] for l in lines[:2]]}", flush=True)
    finally:
        [b.kill() for b in burn]
        if how == "dark": session.screen_on()
        cover(False); mcp.stop(); w.close()
        if I: DROPS[name] = f"asked at a frame {len(FR)} times, the frame's page said and dropped {sum(FR and [d for d, _ in FR])} times in {sum(d > 0 for d, _ in FR)} of them, on a bare part {sum(b for _, b in FR)} times in {sum(b > 0 for _, b in FR)}"; print("DROPPED", BROWSER, name, DROPS[name], flush=True)
        SUM[name] = f"{dict(got['look'])} | {dict(got['step'])} | {early if not plain else '-'} | " + (f"median {statistics.median(true_after):.0f}, longest {max(true_after)}" if true_after else "never") + (f"; proof after the script's end: {min(gaps):.0f} to {max(gaps):.0f}" if gaps else ""); print("SUM", BROWSER, name, SUM[name], flush=True)
def covered(rounds):
    """A drawn page that is busy is asked, and 0.3 s later its window is covered. How long after the browser hides it does the look end, and what is said?"""
    cover(False); time.sleep(.3); w = Web("sign?slow=5000", **EXE); h = next(h for h in every(u.EnumWindows) if pid_of(h) == w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))); u.SetWindowPos(H(h), None, 60, 60, 900, 560, 0x14); app = str(w.pid); got, took, n = collections.Counter(), [], 0
    try:
        c = start("MISSED", True, TRIAL_STOPS="1")
        for k in range(rounds):
            cover(False)
            if not until(lambda: re.search(rf"\bNumber {n}\b", c.look(app)[1]), 20, .1): got["didn't count: never known"] += 1; continue
            cover(True)
            if not until(lambda: not shown(h), 10): got["didn't count: it stayed drawn"] += 1; continue
            since, n = len(w.posts), n + 1; w.goes.put(str(n)); until(lambda: any(s["what"] == "changed" for _, s in w.posts[since:]), 5); cover(False); until(lambda: shown(h), 3, 0); time.sleep(.02)
            out = []; t0 = time.time(); call = threading.Thread(target=lambda: out.append((c.look(app)[1], time.time()))); call.start(); time.sleep(.3); cover(True); hid = time.time() if until(lambda: not shown(h), 4, 0) else 0; call.join(); line = (proofs(t0) or ["nothing asked"])[0]; told = re.search(r"\bNumber (\d+)", out[0][0])
            what = "didn't count: it wasn't hidden while it was busy" if not hid or hid > t0 + 4.5 else "BAD: told" if told else "stopped" if "STOPPED" in line else "BAD: asked on"
            got[what] += 1; hid and what == "stopped" and took.append((out[0][1] - hid) * 1000); print(f"ROUND covered {k} | {what} | hidden {round((hid - t0) * 1000)} ms after the look began, which ended {round((out[0][1] - hid) * 1000)} ms after that | {line[22:300]}", flush=True); time.sleep(3)
    finally:
        cover(False); mcp.stop(); w.close(); SUM["covered"] = f"{dict(got)} | | {sum(v for k, v in got.items() if k.startswith('BAD'))} | " + (f"the look ended {min(took):.0f} to {max(took):.0f} ms after the page was hidden" if took else "none"); print("SUM", BROWSER, "covered", SUM["covered"], flush=True)
def leftover(name, rounds):
    """What a look that gave up asked is answered late, just before the page changes again. The page is busy, lets go for 0 to 10 ms, changes again and is busy for 0.5 s; every core is busy, too.
    The second look asks first within -2 to 8 ms of that second change. Only the looks that began after it decide. It may tell the first change only if the page answered before the second. -one: the planted fault, one switch is enough."""
    cover(False); time.sleep(.3); w = Web("sign?twice", **EXE); got, begins, late = collections.Counter(), [], []; n = 0; when = here.OUT / "sign.at"; burn = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(os.cpu_count())]
    h = next(h for h in every(u.EnumWindows) if pid_of(h) == w.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))); u.SetWindowPos(H(h), None, 60, 60, 900, 560, 0x14); app = str(w.pid)
    def number(out): m = re.search(r"\bNumber (\d+)", out); return int(m[1]) if m else None
    try:
        c = start("SOON", True, TRIAL_GIVES_UP="1300", TRIAL_AT=str(when), **({"TRIAL_NEEDS_ONE": "1"} if name.endswith("one") else {}))
        for k in range(rounds):
            cover(False)
            if not until(lambda: number(c.look(app)[1]) == n, 20, .1): got["didn't count: never known"] += 1; continue
            cover(True)
            if not until(lambda: not shown(h), 10): got["didn't count: it stayed drawn"] += 1; continue
            time.sleep(3.5); since = len(w.posts); first, n = n + 1, n + 2; T1 = time.time() + 2.8; T2 = T1 + random.uniform(0, .01); w.goes.put(f"{first} {T1 * 1000:.0f} {T2 * 1000:.0f}")
            said = lambda what: [s["at"] for _, s in w.posts[since:] if s["what"] == what]
            if not until(lambda: said("changed"), 5): got["didn't count: the page didn't change"] += 1; continue
            t0 = time.time(); a = number(c.look(app)[1]); gave_up = time.time(); lines = proofs(t0); before = T2 - .25; when.write_text(f"{T2 - .002 + .010 * k / max(1, rounds - 1):.4f}")
            while time.time() < before: time.sleep(.0005)
            t1 = time.time(); r = number(c.look(app)[1]); until(lambda: said("free") and said("again"), 3); mine = proofs(t1); change, free = (said("again") or [0])[0], (said("free") or [0])[0]
            if not (a is None and lines and "NEVER" in lines[-1] and gave_up < T1): got["didn't count: the first look didn't give up in time"] += 1; print(f"ROUND {name} {k}: {a} {lines[-1:]}", flush=True); continue
            if not change or not free or not mine: got["didn't count: no second change, or nothing asked"] += 1; continue
            began = round((float((re.search(r"asks=([\d.]+)", mine[0]) or [0, 0])[1]) - change) * 1000, 1); at = [float(m[1]) for l in mine for m in re.finditer(r"PROVEN[^/]*?at=([\d.]+)", l)]
            if not -30 <= began <= 60: got["didn't count: the second look came too early or late, or gave up"] += 1; print(f"ROUND {name} {k}: began {began}: {mine[:1]}", flush=True); continue
            what = "not told" if r is None and not at else "began before the second change, not judged" if began < 0 else "BAD: a proof while it was busy" if at and at[0] < free - .002 else "BAD: the first change" if r == first else "right" if r == n else f"? {r}"
            got[what] += 1; begins.append(began); at and at[0] > change and late.append((at[0] - free) * 1000)
            print(f"ROUND {name} {k} | {what} | the look began {began} ms after the second change, the proof {[round((x - free) * 1000) for x in at]} ms after the script let go | {[l[22:300] for l in lines[-1:] + mine[:1]]}", flush=True)
    finally:
        [b.kill() for b in burn]; cover(False); mcp.stop(); w.close()
        SUM[name] = f"{dict(got)} | | {sum(v for k, v in got.items() if k.startswith('BAD'))} | " + (f"looks began {min(begins)} to {max(begins)} ms after the second change, {sum(0 <= b <= 5 for b in begins)} of them within 0 to 5" if begins else "none"); print("SUM", BROWSER, name, SUM[name], flush=True)
def sites():
    """A browser of its own with an empty profile, and no proxy as our own pages have, or no site would be reached."""
    import shutil, tempfile
    cover(False); at = tempfile.mkdtemp(prefix="thirdhand-sites-"); got = collections.Counter(); moves = 0; os.environ["TRIAL_IN_SIGHT"] = "1"
    def opens(url, **more): return subprocess.Popen([PROGRAM, f"--user-data-dir={at}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url], startupinfo=subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4), **more)
    ours = opens("about:blank"); mine = lambda: [h for h in every(u.EnumWindows) if pid_of(h) == ours.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(H(h))]
    try:
        if not until(mine, 20, .1): raise SystemExit("the browser for the sites didn't open")
        h, app = mine()[0], str(ours.pid); u.SetWindowPos(H(h), None, 60, 60, 1200, 800, 0x14); c = start("", True, TRIAL_IN_SIGHT="1")
        for s in SITES:
            opens("https://" + s); time.sleep(7); c.look(app); t0 = time.time(); out = c.look(app)[1]; b = ctypes.create_unicode_buffer(100); u.GetWindowTextW(H(h), b, 100)
            lines = proofs(t0); parts = lines[-1].split(" / FRAME") if lines else []; why = lambda part: (re.search(r"PROVEN took \d+|STOPPED|NEVER \w+|NOTHING SMALL|NO PLACE|OUT OF SIGHT|no page", part) or ["not said"])[0]
            lost = bool(re.search(r"ERR_[A-Z_]+|can.t be reached", out)); moved = [bool(re.search(r"last \w*[mM]|moved [1-9]", part)) for part in parts]; moves += any(moved)
            r = "didn't load" if lost else "nothing asked" if not parts else "PROVEN" if "PROVEN" in parts[0] else why(parts[0]); got[r] += 1
            print(f"SITE {s} | {b.value[:50]!r} | {r} | {[why(x) for x in parts[:1]]} | frames {len(parts) - 1 if parts else 0}, proven {sum("PROVEN" in x for x in parts[1:])}: {[why(x) for x in parts[1:]]} | all together {re.findall(r"ALL (\d+) ms", lines[-1]) if lines else []} ms | dropped {[int(m[1]) for x in parts if (m := re.search(r'dropped (\d+)', x))]} | moved {moved} | {[x[:200] for x in parts[:1]]}", flush=True)
    finally: mcp.stop(); subprocess.run(["taskkill", "/F", "/T", "/PID", str(ours.pid)], capture_output=True); time.sleep(1); shutil.rmtree(at, ignore_errors=True); SUM["sites"] = f"{dict(got)}, something moved while it was asked on {moves} | | | "; print("SUM", BROWSER, "sites", SUM["sites"], flush=True)
print("SCREEN", session.state(), flush=True); session.touched(); bad = 0
for a in sys.argv[2:]:
    name, _, many = a.partition(":"); print(f"\n== {name}", flush=True)
    try: sites() if name == "sites" else idle(int(many)) if name == "idle" else covered(int(many)) if name == "covered" else leftover(name, int(many)) if name.startswith("leftover") else kind(name, int(many))
    except (Exception, SystemExit): import traceback; traceback.print_exc(); bad = 1
print("\n| | looks | steps | an answer before the script let go | true after, ms |\n|---|---|---|---|---|"); [print(f"| {BROWSER}, {n} | {s} |") for n, s in SUM.items()]
print("ALL THAT PAGES FELT in rounds with a look and no mouse:", dict(FELT)); person.terminate(); sys.exit(bad)
