"""An app's own cursor moves between the agent's look and its key: the app is busy for a moment, and then the cursor is in a password field. A key the
agent meant for the name must never arrive there if it went after that. One that went before waits in the busy app, and is only counted. What the app itself was told counts. `PROOF` is a checkout with proof/apps built.

  moves.py APP [ROUNDS]     wpf or winui, which draw their fields: no field has a window of its own there, and Windows says nothing of the move
"""
import collections, os, pathlib, random, sys, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_MOVES"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS, MOVED = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 60, "the cursor has moved since the look"
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True); app = check.App(NAME, page="moves.html"); person = clicks.Person() if NAME != 'web' else None; ends, caught, late, why = collections.Counter(), 0, 0, collections.Counter(); seed = random.randrange(10**6); random.seed(seed)
def sent(moved, busy):
    """When the key went, against the move of the cursor as the app wrote it down. One that went before, or while the app was busy, waited there and nobody could have
    known. One that went after the move is this program's fault."""
    went = [float(l.split(" ", 1)[0]) for l in here.TRACE.read_text("utf8", errors="replace").splitlines() if l.endswith("a key goes")]
    if not went or not moved: return "at no known time"
    by = round(went[-1] * 1000 - moved["at"] / 1000); return f"{'after the move' if by > 0 else 'while it was busy' if by > -busy else 'before it was busy'}, {by} ms from the move"
def in_front():
    """A browser gets keys only where the person left it in front, and they do nothing in it for a while."""
    pid = int(app.id)
    if here.front_app().endswith(f" {pid}"): return
    clicks.bring(pid); time.sleep(3); print("       brought to the front:", here.front_app(), flush=True)
traced = lambda: here.TRACE.read_text("utf8", errors="replace").count(MOVED)
try:
    if NAME != "web": person.front()
    # From before the key's first look until long after it went, in even steps and in no order.
    for after in random.sample([n * 1200 // ROUNDS for n in range(ROUNDS)], ROUNDS):
        if NAME == "web": in_front()
        busy = random.choice((40, 80, 150)); before, was = len(app.rows()), traced(); when = f"{after} {busy} {before}"
        ok, out, ms = c.act(app.id, ("type", "Moves after", when), ("press", "z")); moved = app.told("moved", when, seconds=4); time.sleep(.15)
        there = [r["control"] for r in app.rows()[before:] if r["what"] == "key there"]; held = traced() > was; caught += held
        end = "in the password" if "Password" in there else "in the name" if there else "held back, as the cursor had moved" if held else "refused before that"; ends[end] += 1
        if not moved: ends["the cursor never moved"] += 1
        if not there: why[out.strip().splitlines()[0][:160] if ok else next((l for l in out.splitlines() if "2." in l), out)[:200]] += 1
        if "Password" in there: print(f"       {after} ms, busy {busy} ms, answered in {ms} ms; the key went {(when_ := sent(moved, busy))}: {out.splitlines()[:3]}", flush=True); late += not when_.startswith(("before", "while"))
finally: app.close(); person and person.p.kill(); mcp.stop()
print(f"{NAME}: {ends['in the password']} keys in the password, {late} of them sent after the cursor had moved")
print(f"{NAME}, seed {seed}: {dict(ends)}"); [print(f"       {n}x {w}") for w, n in why.most_common(6)]
here.TRACE.unlink()
# The gap is some milliseconds, so in a short run no key may fall into it: 7 of 240 did in run 52503426753.
print(f"{NAME}: {caught} keys held back in that gap" + ("" if caught else ", so this run doesn't show the last look at work"))
bad = [name for name, good in (("no key that went after the cursor had moved arrives in the password", not late), ("the cursor moves in every round", not ends["the cursor never moved"]), ("a key arrives where it was meant", ends["in the name"])) if not (print("ok  " if good else "FAIL", name) or good)]
sys.exit(bool(bad))
