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
     slow       as again, and the page's own thread is busy for 500 ms once it is seen again, before it draws. slower: 2 s
     big        as again, with a page of 3,000 lines while every core of the machine is busy
     dark       the agent knows the page, then the display goes off, the page changes, and the agent presses the button by the name it had
     two        two windows of one browser, the preview window never comes: one in sight, the other covered. Which inner window is whose, and does it tell the old page?
     hit1, hit2, hit-dark   as missed, missed and unlit, but before each look every page is asked once or twice what lies at its middle. Does that bring it up to date?
     sure-X     as X, but before each look every page is asked until it is proven that it has answered since. sure-busy: missed, and the page is busy 300 of every 310 ms
     away       covered, the preview window never comes, and the page goes to another website by itself: are the browser's address, the page's own and what is in it equally old?
     away-dark  the same with the display off
     locked, locked-seen   covered or in sight; the page changes while the computer is locked, and the look comes as soon as Windows says it isn't. Nothing here
                unlocks it: a hosted machine that signs in by itself does. So this is no person's sign-in with a PIN
     saver, saver-seen     the same with a screen saver without a password
  BROWSER can be wpf, winforms, win32 or winui too, for locked and saver
"""
import collections, ctypes, os, random, re, statistics, subprocess, sys, threading, time, pathlib, json
from ctypes import wintypes as t
sys.path[:0] = [str(pathlib.Path(__file__).parent / "web")]
import here, mcp, session, told
from web import Web
u, dwm = ctypes.windll.user32, ctypes.windll.dwmapi; H = ctypes.c_void_p
for f in (u.FindWindowExW, u.GetWindow, u.GetTopWindow): f.restype = H
EACH = ctypes.WINFUNCTYPE(ctypes.c_int, H, H); BROWSER = sys.argv[1]
EXE = {} if BROWSER != "edge" else {"browser": "Microsoft/Edge/Application/msedge.exe"}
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
def open_browser(page="old"):
    cover(False); w = Web(page, **EXE); h = window_of(w.pid); u.SetWindowPos(H(h), None, 60, 60, 900, 560, 0x14); w.h = h; w.n = 0; return w
def reads(c, w):
    """What a look has: the number, or that the page is loading, or that it has none."""
    out = c.look(str(w.pid))[1]; m = re.search(r"Number (\d+)", out); return int(m[1]) if m else "loading" if "still loading" in out else "no page"
SUM = {}
def so(kind, w, before=False):
    """Whether it is as the kind says, by Windows' own word. Before a round also whether the preview window has gone, or is still there."""
    lit = session.SCREEN["now"] != "off"; is_min = bool(u.IsIconic(H(w.h))); cov = covered(w.h)
    ok = {"minimised": is_min and lit, "unlit": cov and not lit, "dark": cov and not lit, "unlit-seen": not cov and not is_min and not lit}.get(kind, cov and not is_min and lit)
    if before and kind in ("again", "real", "shown", "missed", "busy", "slow", "slower", "big"): ok = ok and preview() == (kind == "shown")
    return ok and session.flags() == 1 and session.desktop() == "Default", {"covered": cov, "minimised": is_min, "lit": lit, "preview": preview(), "surface": surface(w.h), "the browser says": seen(w)}
def fresh_start(kind, c, w):
    """The agent knows the page as it is now."""
    if kind in ("missed", "busy"): cover(False)
    ok = until(lambda: reads(c, w) == w.n, 10, .1)
    if kind in ("missed", "busy"): cover(True); until(lambda: seen(w) == "hidden", 6)
    return ok
def begin(kind):
    """Lock it, or start the saver, and see that it is so."""
    if kind.startswith("locked"): return session.lock()
    u.PostMessageW(H(THEIRS), 0x112, ctypes.c_size_t(0xF140), None); return until(told.saver, 10)
def end(kind):
    """Until Windows says that it is over. How long that took."""
    t0 = time.time()
    if kind.startswith("saver"): time.sleep(.5); u.mouse_event(1, 40, 0, 0, 0); time.sleep(.05); u.mouse_event(1, -40, 0, 0, 0)
    ok = until(lambda: session.flags() == 1 and not told.saver() and session.desktop() == "Default", 120, .002); return ok, round(time.time() - t0, 2)
def away(kind): return session.flags() == 0 if kind.startswith("locked") else told.saver()
def news(t0): return [(round((a - t0) * 1000), way, what) for a, way, what in told.heard[-8:] if -3 < a - t0 < 5]
def tell(kind, k, first, looks, true_at, good, more, t0):
    time.sleep(.3); print(f"ROUND {kind} {k} | counts {good} | {first} | true in the look begun at {true_at} ms | {more} | looks (begun, ended, what) {looks[:8]}{'...' if len(looks) > 8 else ''} | Windows told, ms from the first look: {news(t0)}", flush=True); return (first if good else "DOESN'T COUNT"), true_at
def look_until(read, new, seconds=20):
    t0, looks = time.time(), []
    while time.time() - t0 < seconds:
        a = time.time(); r = read(); looks.append((round((a - t0) * 1000), round((time.time() - t0) * 1000), r))
        if r == new: break
        time.sleep(.02)
    return t0, looks, looks[-1][0] if looks[-1][2] == new else None
def go_away(kind, c, w, k):
    if not until(lambda: reads(c, w) == w.n, 10, .1): print(f"ROUND {kind} {k}: the agent never knew the page to begin with", flush=True); return "never known", None
    seen_ok = covered(w.h) != kind.endswith("seen")
    if not begin(kind): print(f"ROUND {kind} {k}: it didn't begin; {session.state()}", flush=True); return "didn't begin", None
    time.sleep(.3); old, since = w.n, len(w.posts); w.n += 1; w.goes.put(str(w.n)); came = until(lambda: said(w, "changed", since, w.n), 5); still = away(kind); inner = surface(w.h); trace = Traces(w.h); ok, took = end(kind)
    if not ok: trace.end(); raise RuntimeError(f"it never ended: {session.state()}")
    t0, looks, true_at = look_until(lambda: reads(c, w), w.n); shift = round((t0 - trace.began) * 1000); traces = [(ms - shift, *x) for ms, *x in trace.end()]; first = {w.n: "new", old: "OLD"}.get(looks[0][2], str(looks[0][2]))
    return tell(kind, k, first, looks, true_at, bool(came and still and seen_ok), f"changed while it was so: {bool(came and still)}, covered as meant: {seen_ok}, inner window while it was so: {inner}, then (ms from the first look): {traces[:10]}, the browser said {came and said(w, 'changed', since, w.n)[1]['seen']}, over after {took} s, flag {session.flags()}, desktop {session.desktop()}, page {[(round((a - t0) * 1000), s['what'], s['seen'], s['n']) for a, s in w.posts[since:]][:8]}", t0)
def go_native(kind, c, app, k):
    """The app changes a line of its own 0.7 or 0.8 s after a press, and writes down when. The lock comes in between."""
    button, word, what, other = (("Clear after 700 ms", "Cleared", "cleared", "All is well"), ("Check", "All is well", "answered", "Cleared"))[k % 2]; before = len(app.rows()); c.act(app.id, ("click", button)); began = begin(kind); at = time.time()
    came = until(lambda: any(r["what"] == what for r in app.rows()[before:]), 4); row = next((r for r in app.rows()[before:] if r["what"] == what), None); still = away(kind); ok, took = end(kind)
    if not ok: raise RuntimeError(f"it never ended: {session.state()}")
    t0, looks, true_at = look_until(lambda: "new" if word in c.look(app.id)[1] else "OLD", "new")
    return tell(kind, k, looks[0][2], looks, true_at, bool(began and came and still and row["at"] / 1e6 > at - .05), f"over after {took} s, the app changed {came and round(row['at'] / 1e6 - at, 2)} s after it began, flag {session.flags()}, desktop {session.desktop()}", t0)
def go(kind, c, w, k, deed):
    if not fresh_start(kind, c, w): print(f"ROUND {kind} {k}: the agent never knew the page to begin with", flush=True); return "never known", None
    if kind == "minimised": here.minimise(w.pid)
    if kind == "dark" and not session.screen_off(): return "the display stayed on", None
    time.sleep({"shown": 5, "real": 60, "again": 3.5, "slow": 3.5, "slower": 3.5, "big": 3.5}.get(kind, 1.5)); old, since = w.n, len(w.posts)
    w.n += 1; w.goes.put(str(w.n)); came = until(lambda: said(w, "changed", since, w.n), 20 if kind == "big" else 5)
    if not came: print(f"ROUND {kind} {k}: the page didn't change", flush=True); return "the page didn't change", None
    changed = said(w, "changed", since, w.n)[1]; lag = random.uniform(.3, 1.2); time.sleep(lag); good, was = so(kind, w, True); drawn = bool(said(w, "drawn after changed", since, w.n)); trace, t0, looks = Traces(w.h), time.time(), []; told = ""
    if deed:
        presses = w.state["presses"]; _, out, ms = c.act(str(w.pid), ("click", f"Option {old}")); took = round((time.time() - t0) * 1000); until(lambda: said(w, "pressed", since), 1); hit = said(w, "pressed", since)
        told = "done" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent" if "SENT" in out else "refused"; first = f"pressed what is now another button, told {told}" if hit else "nothing pressed, " + told
    limit = 3 if kind in ("missed", "busy", "dark") else 8
    while time.time() - t0 < limit:
        a = time.time(); r = reads(c, w); looks.append((round((a - t0) * 1000), round((time.time() - t0) * 1000), r))
        if r == w.n: break
        time.sleep(.02)
    if not deed: first = {w.n: "new", old: "OLD"}.get(looks[0][2], str(looks[0][2]))
    after, now = so(kind, w) if kind != "minimised" else (True, {}); traces = trace.end(); true_at = looks[-1][0] if looks[-1][2] == w.n else None
    if kind == "dark": session.screen_on()
    page = [(round((at - t0) * 1000), s["what"], s["seen"], s["n"]) for at, s in w.posts[since:] if at > t0]
    print(f"ROUND {kind} {k} {'step' if deed else 'look'} | counts {good and after} | {first} | true in the look begun at {true_at} ms | {lag:.2f} s after the change, drawn before: {drawn}, it said it was {changed['seen']} | before {was} | looks (begun, ended, what) {looks[:6]}{'...' if len(looks) > 6 else ''} | Windows {traces[:10]} | page {page[:8]}" + (f" | {re.sub(chr(10), ' ', out)[:220]}" if deed else ""), flush=True)
    return (first if good and after else "DOESN'T COUNT"), (true_at if not deed else None)
def count(name, got, times): SUM[name] = (dict(got), {}, f"the first true look began after, ms: median {statistics.median(times):.0f}, longest {max(times)}, 95 of 100 within {sorted(times)[int(.95 * (len(times) - 1))]}" if times else "never true"); print("SUM", BROWSER, name, SUM[name], flush=True)
def kind_away(name, rounds):
    c = start(); got, times = collections.Counter(), []; native = BROWSER in ("wpf", "winforms", "win32", "winui")
    if native:
        sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); here.WINDOWS, here.close_thirdhand = True, mcp.stop; import check; check.App.how_it_opened = lambda app, shown: ""; app = check.App(BROWSER); cover(True)
    else: app = open_browser(); cover(not name.endswith("seen"))
    try:
        for k in range(rounds):
            r, at = (go_native if native else go_away)(name, c, app, k); got[r] += 1
            if at is not None: times.append(at)
            if r == "didn't begin" and got[r] > 2: break
            time.sleep(1)
    finally: count(name, got, times); session.flags() == 1 and (cover(True), app.close())
def hosts(pid):
    """Of each page UI Automation knows of in this browser: its name, whether it is said to be on the screen, and the windows that lie around it, the nearest first."""
    r = here.sh("powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient,UIAutomationTypes; $A=[Windows.Automation.AutomationElement]; $T=[Windows.Automation.TreeScope]; $W=[Windows.Automation.TreeWalker]::RawViewWalker; foreach($x in $A::RootElement.FindAll($T::Children,(New-Object Windows.Automation.PropertyCondition($A::ProcessIdProperty,%d)))){ foreach($d in $x.FindAll($T::Descendants,(New-Object Windows.Automation.PropertyCondition($A::ControlTypeProperty,[Windows.Automation.ControlType]::Document)))){ $o=@(); $p=$d; while($p){ if($p.Current.NativeWindowHandle){ $o += $p.Current.ClassName + ' ' + $p.Current.NativeWindowHandle }; $p=$W.GetParent($p) }; \"PAGE '$($d.Current.Name)' in: $($o -join ' < ')\" } }" % pid); return (r.stdout + r.stderr[:300]).strip().splitlines()
def inner(h):
    """Every inner window in this one, and whether it is shown."""
    got = []
    @EACH
    def each(c, _):
        if cls(c) == "Chrome_RenderWidgetHostHWND": got.append((c, bool(u.IsWindowVisible(H(c)))))
        return True
    u.EnumChildWindows(H(h), each, None); return got
def two_windows(rounds):
    c = start(TRIAL_MISSED="1"); got = collections.Counter(); w = open_browser(); a = w.h; exe = pathlib.Path(os.environ["ProgramFiles"] if BROWSER == "chrome" else os.environ["ProgramFiles(x86)"], EXE.get("browser", "Google/Chrome/Application/chrome.exe"))
    subprocess.Popen([exe, f"--user-data-dir={w.profile}", "--new-window", w.url + "old?2"], startupinfo=subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4)); until(lambda: w.posts2, 20); time.sleep(1)
    b = next(h for h in tops() if pid_of(h) == w.pid and cls(h) == "Chrome_WidgetWin_1" and h != a); size = (900, 560); above = 0
    def title(h): t_ = ctypes.create_unicode_buffer(100); u.GetWindowTextW(H(h), t_, 100); return t_.value
    print("WINDOWS", {a: title(a), b: title(b)}, flush=True)
    def numbers(): out = c.look(str(w.pid))[1]; parts = re.split(r'(?=page "|window ")', out); return {k: next((int(m[1]) for p in parts if k in p.split(chr(10))[0] and (m := re.search(r"Number (\d+)", p))), None) for k in ("Old or new", "The other one")}
    try:
        for k in range(rounds):
            # Both in sight and known; then the person's window goes over one of them only.
            cover(False); u.SetWindowPos(H(a), None, 0, 0, 480, 560, 0x14); time.sleep(.1); u.SetWindowPos(H(b), None, rect(a)[2] + 8, 0, 480, 560, 0x14); time.sleep(.1); hidden, seen_one, posts = ((a, b, w.posts), (b, a, w.posts2))[k % 2]; time.sleep(.5); known = numbers()
            u.ShowWindow(H(THEIRS), 4); l_, t_, r_, b_ = rect(hidden); u.SetWindowPos(H(THEIRS), H(-1), l_ - 2, t_ - 2, r_ - l_ + 4, b_ - t_ + 4, 0x10); until(lambda: posts[-1][1]["seen"] == "hidden" and any(s["what"] == "seen" for _, s in posts), 6); time.sleep(1)
            n = 100 + k; w.goes.put(str(n)); w.goes2.put(str(n)); time.sleep(1.5); says = {name: (p[-1][1]["n"], p[-1][1]["seen"]) for name, p in (("Old or new", w.posts), ("The other one", w.posts2))}; now = numbers(); signs = {"covered one": [s for _, s in inner(hidden)], "one in sight": [s for _, s in inner(seen_one)]}; proven = (covered(hidden), covered(seen_one))
            name = {a: "Old or new", b: "The other one"}; result = f"covered page {'OLD' if now[name[hidden]] != n else 'new'}, its inner window {signs['covered one']}; page in sight {'OLD' if now[name[seen_one]] != n else 'new'}, its inner window {signs['one in sight']}"; ok = proven == (True, False); got[result if ok else "DOESN'T COUNT"] += 1
            print(f"ROUND two {k} | counts {ok} | {result} | covered {proven}, where {rect(THEIRS)} over {rect(hidden)}, beside {rect(seen_one)} | knew {known}, now looks have {now}, the pages say {says}", flush=True)
            if k < 2: print("  hosts", hosts(w.pid), "handles", {name[h]: inner(h) for h in (a, b)}, flush=True)
    finally: u.SetWindowPos(H(THEIRS), H(-2), 0, 0, 1000, 700, 0x10); cover(True); w.close(); SUM["two"] = (dict(got), {}, ""); print("SUM", BROWSER, "two", SUM["two"], flush=True)
def tells(w):
    """What UI Automation and the window itself say of whose page this is, each by itself."""
    r = here.sh("powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient,UIAutomationTypes; $A=[Windows.Automation.AutomationElement]; $T=[Windows.Automation.TreeScope]; $V=[Windows.Automation.ValuePattern]::ValueProperty; $x=$A::FromHandle([IntPtr]%d); foreach($k in 'Document','Edit'){ foreach($d in $x.FindAll($T::Descendants,(New-Object Windows.Automation.PropertyCondition($A::ControlTypeProperty,[Windows.Automation.ControlType]::$k)))){ \"$k '$($d.Current.Name)' = $($d.GetCurrentPropertyValue($V))\" } }" % w.h)
    b = ctypes.create_unicode_buffer(200); u.GetWindowTextW(H(w.h), b, 200); return [f"window title = {b.value}"] + (r.stdout + r.stderr[:300]).strip().splitlines()
def gone_elsewhere(name, rounds):
    dark = name == "away-dark"; c = start(**({} if dark else {"TRIAL_MISSED": "1"})); w = open_browser(); got = collections.Counter(); port = w.server.server_port; sites = ((f"127.0.0.1:{port}", "Old or new", "old"), (f"localhost:{port}", "Elsewhere", "old?3"))
    try:
        for k in range(rounds):
            was, to = sites[k % 2], sites[1 - k % 2]; cover(False); knew = until(lambda: was[1] in c.look(str(w.pid))[1], 10, .1); cover(True)
            if dark: session.screen_off()
            hidden = until(lambda: seen(w) == "hidden", 6); time.sleep(.5); since = len(w.posts); w.goes.put(f"http://{to[0]}/{to[2]}"); came = until(lambda: any(s["what"] == "open" and s["host"] == to[0] for _, s in w.posts[since:]), 15); time.sleep(1.5)
            good, was_so = so("dark" if dark else "missed", w); out = c.look(str(w.pid))[1]; uia = tells(w); still = so("dark" if dark else "missed", w)[0]
            page = [l.strip() for l in out.splitlines() if "page " in l or "Number" in l or "Option" in l or "Pay now" in l or "loading" in l.lower()][:6]; text = " ".join(page)
            def age(t_): return ("both" if to[1] in t_ and was[1] in t_ else "NEW" if to[1] in t_ else "old" if was[1] in t_ else "none")
            docs, field = [l for l in uia if l.startswith("Document")], next((l for l in uia if l.startswith("Edit") and ("127.0.0.1" in l or "localhost" in l)), "none"); host = lambda t_: "NEW" if to[0] in t_ else "old" if was[0] in t_ else "none"
            cell = f"window title {age(uia[0])}, address field {host(field)}, page's own address {host(' '.join(docs))}, page's title {age(' '.join(docs))}, thirdhand's look: title {age(text)}, button {'NEW' if ('Pay now' in text) == (to[1] == 'Elsewhere') and ('Pay now' in text or 'Option' in text) else 'old' if 'Pay now' in text or 'Option' in text else 'none'}"
            ok = bool(knew and hidden and came and good and still); got[cell if ok else "DOESN'T COUNT"] += 1; print(f"ROUND {name} {k} | counts {ok} | from {was[0]} to {to[0]} | {cell} | {was_so} | knew it {knew}, hidden {hidden}, arrived {came} | {uia} | look {page}", flush=True)
            if dark: session.screen_on()
    finally:
        if dark: session.screen_on()
        cover(True); w.close(); SUM[name] = (dict(got), {}, ""); print("SUM", BROWSER, name, SUM[name], flush=True)
def kind_of(name, rounds):
    if name.startswith("away"): return gone_elsewhere(name, rounds)
    if name.startswith(("locked", "saver")): return kind_away(name, rounds)
    if name == "two": return two_windows(rounds)
    if name.startswith("sure-"):
        base = name[5:]; log = here.OUT / f"{name}.log"; os.environ.update(TRIAL_HIT="1", TRIAL_SURE="1", TRIAL_HIT_LOG=str(log))
        try: return kind_of(base, rounds)
        finally:
            SUM[name] = SUM.pop(base, None) or ({}, {}, "it broke off"); [os.environ.pop(k) for k in ("TRIAL_HIT", "TRIAL_SURE", "TRIAL_HIT_LOG")]; lines = log.read_text("utf-8").splitlines() if log.exists() else []
            took = sorted(int(m[1]) for l in lines if (m := re.search(r", (\d+) ms, ", l))); print("SUM", BROWSER, name, SUM[name], "\n  asked", len(lines), "times, proven", sum("PROVEN" in l for l in lines), "| ms each: median", took[len(took) // 2] if took else None, "longest", took[-3:], flush=True)
            odd = [l for l in lines if "NEVER" in l or "nothing small" in l or "no place" in l or "no page" in l]; print("  odd", len(odd), *odd[:4], "  first", *lines[:4], sep="\n    ", flush=True)
    if name.startswith("hit"):
        base = "unlit" if name == "hit-dark" else "missed"; log = here.OUT / f"{name}.log"; os.environ.update(TRIAL_HIT=name[3] if name[3].isdigit() else "2", TRIAL_HIT_LOG=str(log))
        try: return kind_in(base, rounds)
        finally:
            SUM[name] = SUM.pop(base, None) or ({}, {}, "it broke off"); [os.environ.pop(k) for k in ("TRIAL_HIT", "TRIAL_HIT_LOG")]; print("SUM", BROWSER, name, SUM[name], "\n  asked:", log.read_text("utf-8").splitlines()[:3] if log.exists() else "never", flush=True)
    burn = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(os.cpu_count())] if name == "big" else []
    try: return kind_in(name, rounds)
    finally: [b.kill() for b in burn]
def kind_in(name, rounds):
    c = start(**({"TRIAL_SOON": "1"} if name in ("again", "slow", "slower", "big") else {"TRIAL_MISSED": "1"} if name in ("missed", "busy") else {})); got = {False: collections.Counter(), True: collections.Counter()}; times = []; w = None
    if name == "later": other = open_browser(); reads(c, other)
    try:
        if name != "later": w = open_browser({"busy": "old?busy=300", "slow": "old?slow=500", "slower": "old?slow=2000", "big": "old?big"}.get(name, "old")); cover(name != "unlit-seen" and name != "minimised")
        if name.startswith("unlit"): until(lambda: reads(c, w) == w.n, 10, .1); print("UNLIT", session.screen_off(), flush=True)
        for k in range(2 * rounds):
            if name == "later": w = open_browser(); cover(True); reads(c, other)
            if name.startswith("unlit") and session.SCREEN["now"] != "off": print("LIT AGAIN", flush=True); session.screen_off()
            try: r, at = go(name, c, w, k, name == "dark" or bool(k % 2))
            finally:
                if name == "later": w.close()
            got[name == "dark" or bool(k % 2)][r] += 1
            if at is not None: times.append(at)
    finally:
        if name.startswith("unlit"): session.screen_on()
        cover(True); (other if name == "later" else w) and (other if name == "later" else w).close()
        SUM[name] = (dict(got[False]), dict(got[True]), f"the first true look began after, ms: median {statistics.median(times):.0f}, longest {max(times)}" if times else "never true"); print("SUM", BROWSER, name, SUM[name], flush=True)
print("SCREEN", session.state(), flush=True); session.touched(); told.start(); print("SIGNS IN BY ITSELF", session.signs_in_by_itself(), flush=True)
if any(a.startswith("saver") for a in sys.argv[2:]):
    import winreg
    with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, r"Control Panel\Desktop") as key: winreg.SetValueEx(key, "SCRNSAVE.EXE", 0, winreg.REG_SZ, r"C:\Windows\System32\scrnsave.scr"); winreg.SetValueEx(key, "ScreenSaverIsSecure", 0, winreg.REG_SZ, "0")
    print("SAVER", [u.SystemParametersInfoW(a, v, None, 2) for a, v in ((0x11, 1), (0x0F, 3600), (0x77, 0))], flush=True)
v = "" if BROWSER not in ("chrome", "edge") else here.sh("powershell", "-NoProfile", "-Command", "(Get-Item '%s').VersionInfo.ProductVersion" % (pathlib.Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe" if BROWSER == "chrome" else pathlib.Path(os.environ["ProgramFiles(x86)"]) / "Microsoft/Edge/Application/msedge.exe")).stdout.strip(); print("VERSION", BROWSER, v, flush=True)
bad = 0
try:
    for a in sys.argv[2:]:
        name, _, n = a.partition(":"); print(f"\n== {name}", flush=True)
        try: kind_of(name, int(n))
        except Exception: import traceback; traceback.print_exc(); bad = 1
finally:
    print("\n| | first look | an agent's step by the old name | |\n|---|---|---|---|")
    for name, (looks, steps, times) in SUM.items(): print(f"| {BROWSER} {v}, {name} | {looks} | {steps} | {times} |")
    told.tell(); person.terminate(); mcp.stop()
sys.exit(bad)
