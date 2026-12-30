"""Counts keys that open an app's own dialog and are told as gone astray: opens.py ARM APP [ROUNDS]"""
import ctypes, os, pathlib, sys, time
os.environ["THIRDHAND_TRACE"] = "1"
import here, mcp
from order import switch_to, t, u
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
arm, name, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3]); SAID = "just as a key was sent"
u.GetShellWindow.restype = u.FindWindowW.restype = u.GetForegroundWindow.restype = t.HWND
c = mcp.start(full=True); app = check.App(name); a = app.id
box = lambda: u.FindWindowW(None, "Rename")
def one(tabs):
    ok, out, _ = c.act(a, ("type", "Email", "ada@example.com"), *[("press", "tab")] * tabs, ("press", "space")); time.sleep(.5); there = bool(box())
    if there: c.act(a, ("click", "Cancel")); time.sleep(.3)
    return ok, out, there
tabs = None
for n in range(1, 16):
    ok, out, there = one(n)
    if there: tabs = n; break
print(f"OPENS {arm} {name}: the button is {tabs} tabs on", "" if tabs else out[:400], flush=True)
if tabs:
    for front in ("in front", "behind"):
        opened = told = done = 0; first = ""
        for n in range(rounds):
            switch_to(u.FindWindowW(None, f"Proof {name}") if front == "in front" else u.GetShellWindow()); time.sleep(2.4)
            ok, out, there = one(tabs); done += ok; opened += there; told += SAID in out
            if SAID in out or not there or not ok: first = first or f"round {n}, opened {there}: {out[:500]!r}"
        print(f"OPENS {arm} {name}, the app {front}: {rounds} tries, opened {opened}, every step done {done}, told of a key gone astray {told}" + (f"\n   {first}" if first else ""), flush=True)
mcp.stop(); app.close()
