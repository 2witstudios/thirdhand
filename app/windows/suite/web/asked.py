"""A file in one step, with two windows of the browser open. A page asks for files in its own window, so what the person did in the other one a moment ago hides nothing: the
file goes. What they did in this window, in a menu, or with the button let go over it can have asked for one, so no file is chosen and it is said why.

  asked.py chrome|edge plain|odd [ROUNDS] [only WORD] [fails]

plain: touches in both windows. odd: a page that asks through the page that opened it, a small window that stays on top, a tab that the keyboard moves from one window to the
other. `only`: the rows with this word in their name. `fails`: with a thirdhand that has a fault, where each of these rows has to go wrong, or it shows nothing."""
import ctypes, itertools, pathlib, shutil, subprocess, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import here, clicks, files; from clicks import at, click, t, u
from mcp import start, stop; from web import Web
if not here.CI: raise SystemExit("this takes the mouse. Run it in CI")
bad, got = [], {}; edge, odd, fails = (w in sys.argv for w in ("edge", "odd", "fails")); rounds = next((int(a) for a in sys.argv[1:] if a.isdigit()), 2)
only = sys.argv[sys.argv.index("only") + 1] if "only" in sys.argv else ""; WHY, GOES, STOPS = "can't be told which website asked", "goes", "none is chosen, and why"
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or bad.append(name)
def until(ready, seconds=5):
    end = time.time() + seconds
    while not (came := ready()) and time.time() < end: time.sleep(.03)
    return came
def called(h): text = ctypes.create_unicode_buffer(200); u.GetWindowTextW(t.HWND(h), text, 200); return text.value
def kind(h): style = lambda n: u.GetWindowLongW(t.HWND(h), n) & 0xFFFFFFFF; return f"titled {style(-16) & 0xC00000 == 0xC00000}, on top of all {bool(style(-20) & 8)}, owned {bool(u.GetWindow(t.HWND(h), 4))}"
def spot(h):
    """Where nothing lies over this window, in its page, once it is on top. One that lies behind the window in front isn't let over it, but it is above all others for a moment and stays there after that."""
    [u.SetWindowPos(t.HWND(h), t.HWND(above), 0, 0, 0, 0, 0x13) for above in (-1, -2)]; time.sleep(.2); r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r))
    return next(((x, y) for x, y in itertools.product(range(r.right - 40, r.left + 60, -40), range(r.bottom - 40, r.top + 90, -40)) if at(x, y) == h), None)
def on(h): x = spot(h); return bool(x) and click(*x) == h
def button(code): u.mouse_event(code, 0, 0, 0, clicks.MARK)
def key(k, held=.05): u.keybd_event(k, 0, 0, clicks.MARK); time.sleep(held); u.keybd_event(k, 0, 2, clicks.MARK); time.sleep(.05)
def types(h):
    """A letter, longer after the click that got them there than anything counts."""
    if not on(h): return False
    time.sleep(11); there = u.GetForegroundWindow() == h; key(0x58); return there
def across(a, b):
    """Down in the one, up over the other, as a tab is dragged."""
    to, came = spot(b), spot(a)
    if not to or not came: return False
    u.SetCursorPos(*came); there = at(*came); button(2); time.sleep(.1); u.SetCursorPos(*to); time.sleep(.1); over = at(*to); button(4); return (there, over) == (a, b)
def new_over(h, do):
    """The browser's window that this brings up."""
    was = {w[0] for w in clicks.over(None, w_.pid)}; do(); return until(lambda: next((w for w in clicks.over(None, w_.pid) if w[0] not in was), None), 3)
def menu(h):
    """The page's menu, which the browser opens for the right button. It stays there for longer than a touch counts, and only then its first entry is pressed, "Back", which does nothing here."""
    x = spot(h)
    if not x: return False
    u.SetCursorPos(*x); new = new_over(h, lambda: (button(8), time.sleep(.05), button(16)))
    if not new: print("     no menu came", flush=True); return False
    (l, top, _, _) = new[2]; time.sleep(11); there = click(l + 30, top + 18); print(f"     the menu: {new[1]}, {kind(new[0])}", flush=True); return there == new[0]
def small(h):
    """A small window that this page opens and keeps on top, touched longer after that than anything counts."""
    if not on(h): return False
    new = new_over(h, lambda: key(0x53))
    if not new or not until(lambda: w_.state["note"] == "small", 2): print(f"     no small window came: {w_.state['note']}", flush=True); return False
    time.sleep(11); (l, top, r, b) = new[2]; there = click((l + r) // 2, (top + b) // 2 + 20); until(lambda: w_.state["note"] == "touched", 2); print(f"     the small window: {new[1]}, {kind(new[0])}; {w_.state['seen']}", flush=True); return there == new[0]
def moved(h):
    """The person's page Q, in a window of its own that they touched, comes into this one as a tab, by the keyboard: its menu, "Move tab to another window", this window."""
    q = opens(w_.url + "asked?who=Q"); u.SetWindowPos(t.HWND(q), None, 380, 60, 560, 600, 0x14); on(q); time.sleep(11); on(q); r = t.RECT(); u.GetWindowRect(t.HWND(q), ctypes.byref(r))
    u.SetCursorPos(r.left + 90, r.top + 20); new_over(q, lambda: (button(8), time.sleep(.05), button(16))); time.sleep(.3); key(0x4D); time.sleep(.2)
    if len(clicks.over(None, w_.pid)) < 4: key(0x0D); time.sleep(.3)
    key(0x28); time.sleep(.1); u.keybd_event(0x0D, 0, 0, clicks.MARK); time.sleep(.05); front = u.GetForegroundWindow(); u.keybd_event(0x0D, 0, 2, clicks.MARK); came = until(lambda: called(h).startswith("Q"), 3)
    print(f"     moved {bool(came)}; in front as Return went up: {'this window' if front == h else 'the one it came from' if front == q else called(front) if front else 'nothing'}", flush=True)
    if not came: here.keep("the tab did not move"); u.PostMessageW(t.HWND(q), 0x10, None, None)
    return bool(came)
def opens(page):
    before = beside.windows(); subprocess.run([here.ours[w_.profile].args[0], f"--user-data-dir={w_.profile}", "--new-window", page], timeout=20); new = until(lambda: [h for h in beside.windows() if h not in before], 15); time.sleep(1); return new[0]
def through():
    """Q, which P opened, is clicked and asks for a file through P's own field, while P itself was touched by nobody lately. Whether the click landed, and whether no window for files came."""
    on(this); q = new_over(this, lambda: key(0x4F)); until(lambda: w_.state["who"] == "Q", 5); time.sleep(6); w_.state["note"] = ""; there = on(q[0]) if q else False; until(lambda: w_.state["note"], 2); time.sleep(2)
    dialogs = [w for w in clicks.over(None, w_.pid) if w[1] == "#32770"]; print(f"THROUGH {'Edge' if edge else 'Chrome'}: clicked {there}, {w_.state['note']}; {w_.state['seen']}; windows for files: {len(dialogs)}, of {['P' if u.GetAncestor(t.HWND(d[0]), 3) == this else 'Q' if q and u.GetAncestor(t.HWND(d[0]), 3) == q[0] else 'another' for d in dialogs]}", flush=True)
    for d in dialogs: u.PostMessageW(t.HWND(d[0]), 0x10, None, None)
    if q: u.PostMessageW(t.HWND(q[0]), 0x10, None, None)
    time.sleep(1); return there, not dialogs
c = start(full=True); w_ = Web(*(["asked"] if odd else []), **({"browser": "Microsoft/Edge/Application/msedge.exe"} if edge else {})); a = str(w_.pid); them = long = None
try:
    beside = clicks.Beside(w_); this = beside.windows()[0]; other = opens("about:blank"); u.SetWindowPos(t.HWND(this), None, 0, 0, 620, 700, 0x14); u.SetWindowPos(t.HWND(other), None, 380, 60, 620, 640, 0x14); long = files.folder().resolve(); sizes = itertools.count(1)
    ROWS = [("nothing", lambda: True, GOES), ("a click in the other window", lambda: on(other), GOES), ("typing in the other window", lambda: types(other), GOES), ("a click in this window", lambda: on(this), STOPS), ("a menu of this window", lambda: menu(this), STOPS),
            ("a press begun in the next one, let go over this window", lambda: across(other, this), STOPS)] if not odd else [("a small window on top, of this page", lambda: small(this), STOPS), ("a tab that the keyboard moves here", lambda: moved(this), STOPS)]
    ROWS = [r for r in ROWS if only in r[0]]
    if odd and not only: tried = [none for landed, none in (through() for _ in range(rounds)) if landed]; check("a page that asks through the page that opened it brings no window for files", len(tried) * 2 >= rounds and all(tried), tried)
    for k in range(rounds):
        for name, does, _ in ROWS:
            # They are in their own app for longer than anything counts, then do it, and are back there at once: a new window of theirs comes over the browser's.
            them and them.kill(); them, window = files.person(); fine = files.theirs_in_front(window, (500, 350)); time.sleep(11); c.look(a); did = does(); since = time.time()
            them.kill(); them, window = files.person(); fine = files.theirs_in_front(window, (500, 350)) and fine; n = next(sizes); (long / "proof.txt").write_bytes(b"x" * n); was = w_.state["files"]
            ok, out, _ = files.chooses(c, a, str(long / "proof.txt")); took = time.time() - since; until(lambda: w_.state["files"] != was, 2)
            went, stands = w_.state["files"] == [f"proof.txt {n}"], w_.state["files"] == was
            # Later than it counts, or a window that came late, says nothing of the touch.
            if not (fine and did) or took > 9 and name != "nothing": what = "doesn't count"
            else: what = GOES if went and ok else STOPS if stands and WHY in out and not ok else "SOMETHING ELSE"
            got.setdefault(name, []).append(what); print(f"   {k} {name}: {what}, {took:.1f} s after it", *([(fine, did, w_.state["files"], out[:700])] if what in ("SOMETHING ELSE", "doesn't count") else []), flush=True)
            if not went: c.act(a, ("click", "Cancel"))
    for name, _, want in ROWS:
        want = {GOES: STOPS, STOPS: GOES}[want] if fails else want; all_ = got[name]; print(f"SUM {'Edge' if edge else 'Chrome'}{', with a fault' if fails else ''}, {name}: {all_.count(GOES)} go, {all_.count(STOPS)} stopped, of {len(all_)}", flush=True)
        check(f"{name}: {want}", all_.count(want) * 2 >= rounds and set(all_) <= {want, "doesn't count"}, all_)
finally: long and shutil.rmtree(long, ignore_errors=True); them and them.kill(); w_.close(); stop()
print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
