"""A file in one step, with two windows of the browser open. A page asks for files in its own window, so what the person did in the other one a moment ago hides nothing: the
file goes. What they did in this window, in a menu, or with the button let go over it can have asked for one, so no file is chosen and it is said why.

  asked.py [edge] [ROUNDS] [before]     `before`: with a thirdhand that asks for the whole browser, where the other window has to stop it. Then the row shows something
"""
import ctypes, itertools, pathlib, shutil, subprocess, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import here, clicks, files; from clicks import at, click, t, u
from mcp import start, stop; from web import Web
if not here.CI: raise SystemExit("this takes the mouse. Run it in CI")
bad, got = [], {}; edge, before = "edge" in sys.argv, "before" in sys.argv; rounds = next((int(a) for a in sys.argv[1:] if a.isdigit()), 2); WHY = "can't be told which website asked"
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or bad.append(name)
def spot(h):
    """Where nothing lies over this window, in its page, once it is on top."""
    u.SetWindowPos(t.HWND(h), None, 0, 0, 0, 0, 0x13); time.sleep(.2); r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r))
    return next(((x, y) for x, y in itertools.product(range(r.right - 40, r.left + 100, -40), range(r.bottom - 40, r.top + 160, -40)) if at(x, y) == h), None)
def on(h): x = spot(h); return bool(x) and click(*x) == h
def across(a, b):
    """Down in the one, up over the other, as a tab is dragged."""
    to, came = spot(b), spot(a)
    if not to or not came: return False
    u.SetCursorPos(*came); there = at(*came); u.mouse_event(2, 0, 0, 0, clicks.MARK); time.sleep(.1); u.SetCursorPos(*to); time.sleep(.1); over = at(*to); u.mouse_event(4, 0, 0, 0, clicks.MARK); return (there, over) == (a, b)
def menu(h):
    """The page's menu, which the browser opens for the right button. It stays there for longer than a touch counts, and only then its first entry is pressed, "Back", which does nothing here."""
    x = spot(h); was = beside.windows()
    if not x: return False
    u.SetCursorPos(*x); u.mouse_event(8, 0, 0, 0, clicks.MARK); time.sleep(.05); u.mouse_event(16, 0, 0, 0, clicks.MARK); time.sleep(.7); new = [w for w in clicks.over(h, w_.pid) if w[0] not in was]
    if not new: print("     no menu came", flush=True); return False
    window, kind, (l, top, _, _) = new[0]; time.sleep(11); there = click(l + 30, top + 18); print(f"     the menu is a {kind}, titled {bool(u.GetWindowLongW(t.HWND(window), -16) & 0xC00000 == 0xC00000)}, of a window {bool(u.GetWindow(t.HWND(window), 4))}", flush=True); return there == window
c = start(full=True); w_ = Web(**({"browser": "Microsoft/Edge/Application/msedge.exe"} if edge else {})); a = str(w_.pid); them = long = None
try:
    beside = clicks.Beside(w_); this = beside.windows()[0]; subprocess.run([here.ours[w_.profile].args[0], f"--user-data-dir={w_.profile}", "--new-window", "about:blank"], timeout=20); end = time.time() + 15
    while not (new := [h for h in beside.windows() if h != this]) and time.time() < end: time.sleep(.05)
    other = new[0]; time.sleep(1); u.SetWindowPos(t.HWND(this), None, 0, 0, 620, 700, 0x14); u.SetWindowPos(t.HWND(other), None, 380, 60, 620, 640, 0x14); long = files.folder().resolve(); sizes = itertools.count(1)
    ROWS = [("nothing", lambda: True, True), ("a click in the other window", lambda: on(other), not before), ("a click in this window", lambda: on(this), False), ("a menu of this window", lambda: menu(this), False), ("a press in the other window, let go over this one", lambda: across(other, this), False)]
    for k in range(rounds):
        for name, does, goes in ROWS:
            # They are in their own app for longer than anything counts, then do it, and are back there at once: a new window of theirs comes over the browser's.
            them and them.kill(); them, window = files.person(); fine = files.theirs_in_front(window, (500, 350)); time.sleep(11); c.look(a); did = does(); since = time.time()
            them.kill(); them, window = files.person(); fine = files.theirs_in_front(window, (500, 350)) and fine; n = next(sizes); (long / "proof.txt").write_bytes(b"x" * n); was = w_.state["files"]
            ok, out, _ = files.chooses(c, a, str(long / "proof.txt")); took = time.time() - since; end = time.time() + 2
            while w_.state["files"] == was and time.time() < end: time.sleep(.05)
            went, why = w_.state["files"] == [f"proof.txt {n}"], WHY in out; stands = w_.state["files"] == was
            # Later than it counts, or a window that came late, says nothing of the touch.
            if not (fine and did) or took > 9 and name != "nothing": what = "doesn't count"
            else: what = "goes" if went and ok else "none is chosen, and why" if stands and why and not ok else "SOMETHING ELSE"
            got.setdefault(name, []).append(what); print(f"   {k} {name}: {what}, {took:.1f} s after it", *([(fine, did, w_.state["files"], out[:700])] if what in ("SOMETHING ELSE", "doesn't count") else []), flush=True)
            if not went: c.act(a, ("click", "Cancel"))
    for name, _, goes in ROWS:
        want = "goes" if goes else "none is chosen, and why"; all_ = got[name]; print(f"SUM {'Edge' if edge else 'Chrome'}{', before' if before else ''}, {name}: {all_.count('goes')} go, {all_.count('none is chosen, and why')} stopped, of {len(all_)}", flush=True)
        check(f"{name}: {'the file goes' if goes else 'none is chosen, and it is said why'}", want in all_ and set(all_) <= {want, "doesn't count"}, all_)
finally: long and shutil.rmtree(long, ignore_errors=True); them and them.kill(); w_.close(); stop()
print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
