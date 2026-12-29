"""An app's own cursor moves between the agent's look and its key: the app is busy for a moment, and then the cursor is in a password field. A key the
agent meant for the name must never arrive there, whenever it is sent. What the app itself was told counts. `PROOF` is a checkout with proof/apps built.

  moves.py APP [ROUNDS]     wpf or winui, which draw their fields: no field has a window of its own there, and Windows says nothing of the move
"""
import collections, os, pathlib, random, sys, time
import here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_MOVES"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS, MOVED = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 60, "the cursor has moved since the look"
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True); app = check.App(NAME); ends, caught, why = collections.Counter(), 0, collections.Counter(); seed = random.randrange(10**6); random.seed(seed)
traced = lambda: here.TRACE.read_text("utf8", errors="replace").count(MOVED)
try:
    # From before the key's first look until long after it went, in even steps and in no order.
    for after in random.sample([n * 1200 // ROUNDS for n in range(ROUNDS)], ROUNDS):
        busy = random.choice((40, 80, 150)); before, was = len(app.rows()), traced(); when = f"{after} {busy} {before}"
        ok, out, ms = c.act(app.id, ("type", "Moves after", when), ("press", "z")); moved = app.told("moved", when, seconds=4); time.sleep(.15)
        there = [r["control"] for r in app.rows()[before:] if r["what"] == "key there"]; held = traced() > was; caught += held
        end = "in the password" if "Password" in there else "in the name" if there else "held back, as the cursor had moved" if held else "refused before that"; ends[end] += 1
        if not moved: ends["the cursor never moved"] += 1
        if not there: why[out.strip().splitlines()[0][:160] if ok else next((l for l in out.splitlines() if "2." in l), out)[:200]] += 1
        if "Password" in there: print(f"       {after} ms, busy {busy} ms, answered in {ms} ms: {out.splitlines()[:3]}", flush=True)
finally: app.close(); mcp.stop()
print(f"{NAME}, seed {seed}: {dict(ends)}"); [print(f"       {n}x {w}") for w, n in why.most_common(6)]
bad = [name for name, good in (("no key arrives in the password", not ends["in the password"]), ("the cursor moves in every round", not ends["the cursor never moved"]), ("a key arrives where it was meant", ends["in the name"]), ("some keys were held back in that gap, or this shows nothing", caught)) if not (print("ok  " if good else "FAIL", name) or good)]
sys.exit(bool(bad))
