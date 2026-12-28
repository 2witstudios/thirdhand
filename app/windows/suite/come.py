"""Throwaway: they come to another window of the app just as the agent works there. Where are they after it, and where do their keys go?  come.py APP TRIES"""
import collections, ctypes, os, pathlib, random, sys, threading, time
import here, mcp
from order import Order, t, u
from typist import Person, arrived, find_field, into, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
def kind(): text = ctypes.create_unicode_buffer(99); u.GetClassNameW(t.HWND(u.GetForegroundWindow()), text, 99); return f"{text.value} at {time.time():.3f}"
NAME = sys.argv[1]; c = mcp.start(full=True); app = check.App(NAME); order = Order(u.FindWindowW(None, f"Proof {NAME}")); seen = collections.Counter()
try:
    field = find_field(app); when = random.Random(os.environ["SEED"]); u.GetWindowTextW
    for n in range(int(sys.argv[2])):
        order.leave(); past = app.rows(); got = {}
        agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("type", "Full name", f"Eve {n}"), ("click", "Email"))[1])); agent.start(); time.sleep(when.uniform(0, .5))
        clicked = time.time(); into(field); person = Person(); agent.join(); time.sleep(.5); person.stop(); rows = app.rows()[len(past):]; whole = arrived(past, past + rows, person.typed); told = "the person came" in got["out"] or "A key of the person's" in got["out"]
        there = title(); seen["whole" if whole else "KEYS ASTRAY", "told" if told else "not told", f"{there} in front"] += 1
        if not whole: print(f"ASTRAY {n}: clicked at {clicked:.3f}, in front while they typed {dict(person.front)}, at the end {there!r}, a {kind()}; told {told}; theirs got {sum(r['control'] == 'Theirs' for r in rows)} of {len(person.typed)}; {[(round(r['at'] / 1e6, 3), r['what'], r['control']) for r in rows[-4:]]}", flush=True)
finally: order.close(); app.close(); mcp.stop()
for k, n in seen.items(): print("COUNT", n, *k, sep=" | ")
