"""Rows far down in a list that makes only those in view: the agent clicks each by the ref a look gave it. The app's own log says which was chosen.
The wanted one has to be, and never another. `PROOF` is a checkout with proof/apps built.

  rows.py APP [TRIES]     win32, winforms, wpf or winui
"""
import collections, os, pathlib, random, re, sys, time
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, TRIES = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 50
c, seen, wrong, said = mcp.start(full=True), collections.Counter(), [], collections.Counter()
pick = random.Random(5); app = None; row = 1001
try:
    for n in range(TRIES):
        # Every fifth is the first step in a new app. After that each lies far from the last.
        if n % 5 == 0:
            if app: app.close()
            app = check.App(NAME); row = 1001
        row = pick.choice([r for r in range(1040, 1201) if abs(r - row) > 30]); want = f"Parcel {row}"
        shown = c.look(app.id)[1]; ref = re.search(rf'\[(e\d+)\] row "{want}"', shown); before = len(app.rows())
        if not ref: seen["not in the look"] += 1; wrong.append(f"{want}: not in the look: {shown[-300:]}"); continue
        began = time.time(); ok, out, _ = c.act(app.id, ("click", ref[1])); end = time.time() + 1; took = time.time() - began
        while not (got := [r["value"] for r in app.rows()[before:] if r["what"] == "selected"]) and time.time() < end: time.sleep(.02)
        # A list without rows of its own tells nothing where it is chosen from outside, as the proof's list of quirks says.
        how = "wanted" if got == [want] else "WRONG ROW" if got else "refused" if not ok else "SAID DONE, NOTHING CHOSEN"
        seen[how, "first" if n % 5 == 0 else "later"] += 1; said[re.sub(r"\d{2,}|e\d+", "#", out.splitlines()[1])[:150] if len(out.splitlines()) > 1 else out[:150]] += 1
        if how != "wanted": wrong.append(f"{want}, try {n}, {took:.1f} s: {how} {got}: {out[:700]}")
finally:
    if app: app.close()
    mcp.stop()
print(f"RESULT {NAME}: {TRIES} rows, {dict(seen)}; {dict(said)}")
for w in wrong[:4]: print("FAIL", w)
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
