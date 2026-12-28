"""Throwaway: the app is slow to look at a press, and the person comes in between. Another window is up before it, or comes while it waits: neither says that
the press was heard, so the lost key has to be told of.  tool.py TRIES"""
import collections, ctypes, os, pathlib, random, sys, threading, time
import here, mcp
from order import Order, switch_to, t, u
from typist import Person, arrived, find_field, into, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
KEY = "A key of the person's came while the app had the keyboard"; c = mcp.start(full=True); seen, bad = collections.Counter(), 0
try:
    for w, kind in enumerate(("nothing else", "a tool window of its own was up", "a box that isn't its own comes")):
        app = check.App("win32"); main = t.HWND(u.FindWindowW(None, "Proof win32")); order = Order(main.value); find_field(app)
        if w == 1: u.PostMessageW(main, 0x8001, 0, 0); time.sleep(.5)
        name = ("", "Tool", "Other")[w]
        for n in range(int(sys.argv[1])):
            order.leave(); time.sleep(.5); past = app.rows(); got = {}; agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("click", "Save"))[1]))
            u.PostMessageW(main, 0x8000, w, 0); agent.start(); end = time.time() + 5
            while not (waits := any(r["what"] == "a press waits" for r in app.rows()[len(past):])) and time.time() < end: time.sleep(.005)
            while name and not (up := u.FindWindowW(None, name)) and time.time() < end: time.sleep(.001)
            time.sleep(.02); switch_to(u.FindWindowW(None, "Theirs")); time.sleep(.05); person = Person(); agent.join(); time.sleep(.5); person.stop(); rows = app.rows()[len(past):]; out = got["out"] + c.look(app.id)[1]
            whole, told = arrived(past, past + rows, person.typed), KEY in out; up = bool(name) and bool(u.FindWindowW(None, name)); seen[kind, f"a press waited {waits}", f"the other window up {up}", "whole" if whole else "A KEY LOST", "told" if told else "not told"] += 1
            if not waits or (not whole and not told) or (name and w == 1 and not up): bad += 1; print("FAIL", kind, n, waits, up, whole, told, person.typed, out[:300], flush=True)
        order.close(); app.close(); time.sleep(.5)
finally: mcp.stop()
for k, n in seen.items(): print("COUNT", n, *k, sep=" | ")
print(f"{bad} wrong"); sys.exit(bool(bad))
