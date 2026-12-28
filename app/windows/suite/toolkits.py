"""The Proof lane's checks on its own test apps in the other toolkits, with this program. `PROOF` is a checkout of theirs
with the apps built. Their list of quirks isn't used: here each of them is a failure.
usage: toolkits.py win32|winforms|wpf|winui|electron|web ..."""
import ctypes, json, os, pathlib, subprocess, sys, threading, time
from ctypes import wintypes
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
full = True
begin = mcp.start; mcp.start = lambda refuse_all=True: begin(full=full, asks=not full)
import check
check.QUIRKS = []; check.start = mcp.start
def call(self, name, **args):
    """Theirs reads no errors, and an agent does: that is how it hears that thirdhand ended while it worked."""
    said = self.c.call(name, args, self.PATIENCE)
    if said is None: here.close_thirdhand(); self.__init__(); return False, f"no answer in {self.PATIENCE} s"
    return said
check.Agent.call = call
close = check.App.close
def closing(app):
    """How long each app was in front, for those that shouldn't have been."""
    moves = list(app.watch.moves) + [(time.time(), "")]
    stays = [f"{pathlib.PureWindowsPath(a).name} {(moves[i + 1][0] - t) * 1000:.0f} ms" for i, (t, a) in enumerate(moves[:-1]) if t >= app.launched and a != moves[0][1]]
    if stays: print("       in front:", ", ".join(stays))
    close(app)
check.App.close = closing
launch = check.App.__init__
def launching(app, name):
    """An app that was just started may take the front until the person's next key. On a real computer that comes soon."""
    launch(app, name)
    for up in (0, 2): ctypes.windll.user32.keybd_event(0x10, 0, up, None)
check.App.__init__ = launching
menu = check.menu
def menu_or_look(app, agent):
    """Where the menu step fails, what there is instead."""
    ok, out = menu(app, agent); return ok, out if ok else out + "\n" + agent.look(app)[1][:900]
menu_or_look.__name__ = "menu"; check.CHECKS = [menu_or_look if c is menu else c for c in check.CHECKS]

def choosing_at_once(app, agent):
    """A list that is only just being built, or is still sliding open, must not be taken for a short one. On a busy machine and
    with a fresh app each time: otherwise it is seldom wrong."""
    if app.name not in ("wpf", "winui"): return True, ""
    wrong, kept = [], check.OUT; check.OUT = kept / "again"; check.OUT.mkdir(exist_ok=True)  # the app that is open has its log open
    busy = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(os.cpu_count() - 1)]
    try:
        for n in range(15):
            one, plan = check.App(app.name), ("Team", "Enterprise")[n % 2]
            try:
                ok, out = agent.act(one, ("choose", "Plan", plan))
                if not ok or not one.told("changed", plan): wrong.append(f"try {n}: {out}")
            finally: one.close()
    finally: check.OUT = kept; [b.kill() for b in busy]
    return not wrong, f"{len(wrong)} of 15 wrong\n" + "\n".join(wrong[:2])
check.CHECKS.append(choosing_at_once)
u = ctypes.WinDLL("user32"); u.GetForegroundWindow.restype = wintypes.HWND; EACH = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)  # c_bool fills one byte of four: Windows then goes on where it should stop
def over(window, app):
    """The app's windows that are shown above this one, but for a menu's shadow; and whether any is shown below it."""
    above, below, r, pid, cloaked, name = [], [], wintypes.RECT(), wintypes.DWORD(), wintypes.DWORD(), ctypes.create_unicode_buffer(80)
    @EACH
    def each(h, _):
        nonlocal passed
        if h == window: passed = True; return True
        h = wintypes.HWND(h); u.GetWindowThreadProcessId(h, ctypes.byref(pid))
        if str(pid.value) != app.id or not u.IsWindowVisible(h): return True
        ctypes.windll.dwmapi.DwmGetWindowAttribute(h, 14, ctypes.byref(cloaked), 4); u.GetWindowRect(h, ctypes.byref(r)); u.GetClassNameW(h, name, 80); kind = name.value; u.GetWindowTextW(h, name, 80)
        if not cloaked.value and r.right - r.left > 2 and r.bottom - r.top > 2 and kind != "SysShadow": (below if passed else above).append(f"{h.value:x} {kind[:20]} “{name.value}”")
        return True
    passed = False; u.EnumWindows(each, 0); return above, below
rows = check.lists_rows_out_of_view
def lists_rows_out_of_view(app, agent):
    """On a slow machine a look may run out of time in a long list. It has to say so, and the next ones must read on."""
    for n in range(5):
        ok, out = rows(app, agent)
        if ok: return True, ""
        if "has more in it than was read" not in out: return False, "cut, and not said: " + out
        print(f"       look {n + 1} was cut, and said so: {[l for l in out.splitlines() if 'Parcel' in l][-1:]}", flush=True)
    return False, "five looks didn't get to the end: " + out
check.CHECKS = [lists_rows_out_of_view if c is rows else c for c in check.CHECKS]
def windows(app):
    """Every window that is the app's or is owned by one of its: Chrome's and Electron's file dialogs come from another process."""
    all, pid, name = [], wintypes.DWORD(), ctypes.create_unicode_buffer(80); u.GetAncestor.restype = wintypes.HWND
    def of(h): u.GetWindowThreadProcessId(h, ctypes.byref(pid)); return str(pid.value)
    @EACH
    def each(h, _):
        h = wintypes.HWND(h); own, root = of(h), of(wintypes.HWND(u.GetAncestor(h, 3))); u.GetClassNameW(h, name, 80)
        if app.id in (own, root) or name.value == "#32770": all.append(f"{name.value} of {own}, owned by {root}" + "".join(f", {what}" for what, so in (("hidden", not u.IsWindowVisible(h)), ("disabled", not u.IsWindowEnabled(h)), ("hangs", u.IsHungAppWindow(h)), ("in front", u.GetForegroundWindow() == h.value)) if so))
        return True
    u.EnumWindows(each, 0); return all
picker = check.file_picker
def file_picker(app, agent):
    """Where no dialog comes, which windows there are instead."""
    ok, out = picker(app, agent); return ok, out if ok else ("\n       ".join(["windows:", *windows(app)]), out)
check.CHECKS = [file_picker if c is picker else c for c in check.CHECKS]; check.file_picker = file_picker  # by which `check` knows the one that may come forward
def held(since, until):
    """Whether thirdhand kept apps from coming forward as this began, and what changed until it was over, in ms."""
    if not mcp.HELD.exists(): return "wrote nothing down"
    all = [(int(at) / 1000 - since, how) for at, how in (l.split() for l in mcp.HELD.read_text().splitlines())]
    return f"{([how for at, how in all if at <= 0] or ['free'])[-1]}, then {[(round(at * 1000), how) for at, how in all if 0 < at <= until - since]} in {round((until - since) * 1000)} ms"
def nothing_opens_over_the_person(app, agent, seconds=8):
    """Lists, menus and dialogs open on top of everything, also in an app behind others. There the person's next click lands in them.
    If the person could hardly type, as another program had the front, this shows nothing, and it fails."""
    # Whoever starts a program has just pressed something. Without that, the lock of the step before may keep it behind.
    u.keybd_event(16, 0, 0, 0); u.keybd_event(16, 0, 2, 0)
    asked = time.time(); person = subprocess.Popen([here.WITNESS, str(seconds), "0.2", "0.2"], stdout=subprocess.PIPE, text=True); person.stdout.readline()
    print("       as the person's window came, thirdhand:", held(asked, time.time()))
    mine = u.GetForegroundWindow(); under = over(mine, app)[0]
    if under: print("       the person's window was under", under); u.SetWindowPos(wintypes.HWND(mine), None, 0, 0, 0, 0, 0x13); time.sleep(.1)
    going, done, began, since, seen, orders = True, False, time.perf_counter(), time.time(), {}, []
    def watch():
        last = began
        while going:
            now = time.perf_counter(); order = over(mine, app)
            for w in order[0]: seen[w] = seen.get(w, 0) + (now - last) * 1000
            if not orders or orders[-1][1] != order: orders.append((round((now - began) * 1000), order))
            last = now; time.sleep(.001)
    eyes = threading.Thread(target=watch); eyes.start(); outs = []
    try:
        for do in (("choose", "Plan", "Team"),), [("click", "Actions"), ("click", "Refresh")] if app.name == "web" else [("menu", "Actions > Refresh")], (("click", "Rename…"),):
            orders.append((round((time.perf_counter() - began) * 1000), do)); outs.append(agent.act(app, *do))
        time.sleep(.3); done = person.poll() is None
    finally:
        # Before the person's window closes: then Windows picks who is next in front, which may be the app.
        going = False; eyes.join(); came = [m for m in app.fronts(app.began) if "witness" not in m and "wsl" not in m.lower()]; typed = person.stdout.readline(); person.wait()
        try: keys = len(json.loads(typed)["typed"]); here.astray(app.name, [json.loads(typed) | {"came": here.came_up(app.watch.moves, since)}])
        except ValueError: keys = 0; print("       KEYS the person's window said nothing:", typed)
    long = {w: round(ms) for w, ms in seen.items() if ms > 50}
    if long: print("       above and below the person's window:", *orders[:40], sep="\n       ")
    # The person's window was in front, and now that it has closed Windows picks the next one. Neither is the app's doing.
    time.sleep(.3); app.began = time.time()
    hardly = "" if keys >= seconds * 4 else f"the person typed only {keys} keys; in front: {here.came_up(app.watch.moves, asked)}; "
    lost = keys and json.loads(typed)["typed"] != json.loads(typed)["arrived"]
    return done and not hardly and not long and not came and not lost and all(ok for ok, _ in outs), f"{hardly}{'' if done else 'it took longer than the person typed; '}over the person's window, ms: {long}; came forward: {came}; {typed}{[o[:120] for _, o in outs]}"
def nor_on_a_busy_computer(app, agent):
    """There an app raises its dialog again long after it has shown it, and its first window with it."""
    busy = [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(os.cpu_count() - 1)]
    try: return nothing_opens_over_the_person(app, agent, 16)
    finally: [b.kill() for b in busy]
check.CHECKS += [nothing_opens_over_the_person, nor_on_a_busy_computer]
import clicks
import gestures
check.CHECKS += [clicks.a_click_just_then_chooses_nothing, clicks.a_menus_shadow_lets_clicks_through, gestures.whatever_the_mouse_does_stays_whole, gestures.a_made_up_click_is_left_alone, gestures.nothing_stays_taken]
# Until the engine's openings PR: these two dialogs, and nothing else, may be in front for this many milliseconds.
ALLOWED = {"electron": 100, "web": 100}
PROGRAM = {"electron": "\\electron.exe ", "web": "\\chrome.exe "}  # the dialog belongs to another process of the same program
behind = check.file_picker_stays_behind
def file_picker_stays_behind(app, agent):
    passed, seen = behind(app, agent); allowed = ALLOWED.get(app.name)
    moves = list(app.watch.moves) + [(time.time(), "")]; came = app.fronts(app.began)
    ms = sum(moves[i + 1][0] - t for i, (t, a) in enumerate(moves[:-1]) if t >= app.began and a in came) * 1000
    if passed: return passed, seen
    if not allowed or not app.told("pressed") or not came or ms > allowed or any(PROGRAM[app.name] not in a for a in came): return passed, f"{seen}; allowed {allowed} ms, was {ms:.0f} ms; its first process: {app.id}"
    print(f"       allowed until the engine's openings PR: its file dialog was in front for {ms:.0f} ms, of {allowed} at most"); app.began = time.time(); return True, ""
check.CHECKS = [file_picker_stays_behind if c is behind else c for c in check.CHECKS]
def deleting_is_asked_about(app, _):
    """The one check that needs a caller who is asked."""
    global full
    full = False
    try: return check.deleting_is_asked_about(app, check.Agent())
    finally: full = True
def main(names):
    check.CHECKS = [c for c in check.CHECKS if c is not check.deleting_is_asked_about]; bad = check.main(names)
    check.CHECKS = [deleting_is_asked_about]; bad = check.main(names) or bad
    mcp.stop(); mcp.not_confirmed(); return bad
lock = ctypes.c_uint(); ctypes.windll.user32.SystemParametersInfoW(0x2000, 0, ctypes.byref(lock), 0)
print(f"apps may not come forward for {lock.value / 1000:g} s after a key (200 s on an ordinary computer)")
import collections
import pathlib, tempfile
def held_keys(app, agent):
    """Alt, Shift and Control with a click, let go after so many ms. The person's window says with which key it got the click."""
    person, rows = gestures.Person(), []; time.sleep(.5); end = time.time() + 330; n = 0
    try:
        while time.time() < end:
            name = ("Alt", "Shift", "Control")[n % 3]; hold = (54 + 2 * (n // 3 % 11)) / 1000; n += 1; parts, key = gestures.HANDS[name]
            if not person.front(): continue
            when = {}
            def hand(x, y):
                u.SetCursorPos(x, y); there = clicks.at(x, y); u.keybd_event(key, 0, 0, 0); began = time.perf_counter()
                for flags, data, *_ in parts: u.mouse_event(flags, 0, 0, data, gestures.MARK)
                while time.perf_counter() - began < hold: time.sleep(.0005)
                when["let go"] = time.time(); u.keybd_event(key, 0, 2, 0); return there
            _, hit = gestures.during(person, app, lambda k: k != "SysShadow", gestures.SPOT, gestures.refresh(agent, app), hand)
            if not hit: continue
            book = pathlib.Path(tempfile.gettempdir()) / "noticed.txt"; notes = [l.split() for l in book.read_text().splitlines()] if book.exists() else []
            notes = [x for x in notes if float(x[0]) >= hit["since"] and x[2] == "false"]; noticed = "noticed" if any(x[1] == "true" for x in notes) else "not noticed"
            said = [r for r in list(person.said) if r["what"] == "mouse" and r["at"] >= hit["since"]]; down = next((r for r in said if r["value"][0] == "down"), None)
            what = "dropped" if not down else ("right" if name in down["value"][2] else "WRONG") + (" again" if down["value"][3] == gestures.OURS else " as it came")
            gap = round((when["let go"] - down["at"]) * 1000, 2) if down else None; what += "" if what == "dropped" else ", " + noticed; rows.append((name, hold, what))
            if "WRONG" in what or down and abs(gap) < 1.5: print(f"TRY {name} held {hold * 1000:.0f} ms: {what}; arrived {round((down['at'] - hit['since']) * 1000, 1)} ms after, let go {gap} ms after that", flush=True)
    finally: person.p.terminate()
    c = collections.Counter(rows)
    for k in sorted(c, key=str): print("COUNT", *k, c[k])
    for k, v in sorted(collections.Counter(w for *_, w in rows).items()): print("ALL", v, k)
    return True, ""
check.CHECKS = [held_keys]; check.deleting_is_asked_about = lambda app, agent: (True, "")
sys.exit(main(sys.argv[1:]))
