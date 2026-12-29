"""Whether an app saves the old text, if it takes a field's text only as the focus leaves it, and an agent writes there and presses Save while the person is in
another window of the app.  usage: left.py APP [ROUNDS]"""
import collections, ctypes, json, os, pathlib, random, re, sys, threading, time
import here, mcp
from order import Order, switch_to, t, u
from typist import Person, arrived, click, find_field, into, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10
c = mcp.start(full=True); app = check.App(NAME); table = collections.defaultdict(collections.Counter); shown = {}
order = Order(u.FindWindowW(None, f"Proof {NAME}"))
WRITE, SAVE = lambda n: ("type", "Email", f"ada{n}@example.com"), ("click", "Save")
def one_call(n): into(field); return c.act(app.id, WRITE(n), SAVE)[1]
def two_calls(n): into(field); a = c.act(app.id, WRITE(n))[1]; return a + "\n---\n" + c.act(app.id, SAVE)[1]
def came_between(n): order.leave(); a = c.act(app.id, WRITE(n))[1]; into(field); return a + "\n---\n" + c.act(app.id, SAVE)[1]
def left_between(n): into(field); a = c.act(app.id, WRITE(n))[1]; order.leave(); return a + "\n---\n" + c.act(app.id, SAVE)[1]
def elsewhere(n): order.leave(); return c.act(app.id, WRITE(n), SAVE)[1]
CASES = {"in the other window, both steps in one call": one_call, "in the other window, a call each": two_calls, "came there between the two": came_between, "was there for the text, gone for Save": left_between, "in another app": elsewhere}
try:
    field = find_field(app); n = 0
    for _ in range(ROUNDS):
        for name, does in CASES.items():
            n += 1; before = len(app.rows()); out = does(n); time.sleep(.4); rows = app.rows()[before:]
            saved = [r["value"] for r in rows if r["what"] == "saved"]; new = f"ada{n}@example.com"
            got = "not saved" if not saved else "the new text" if saved[-1]["kept"] == new else "THE OLD TEXT"
            calls = out.split("\n---\n"); told = ["field was left" in o for o in calls]
            table[name][got, "yes" if told[0] else "no", "" if len(told) < 2 else "yes" if told[1] else "no", title()] += 1
            shown.setdefault((name, got), (saved, [r["what"] + " " + r["control"] for r in rows], out[:900]))
finally: order.close(); app.close(); mcp.stop()
print(f"\n### {NAME}\n\n| The person is | The app saved | Told with the text | Told with Save | In front at the end | Times |\n|---|---|---|---|---|---|")
for name, of in table.items():
    for seen, k in of.items(): print(f"| {name} | " + " | ".join(seen) + f" | {k} |")
for key, what in shown.items(): print("FIRST", key, *what, sep="\n  ")
