"""Two fields say at once that they have the cursor, and only one has it. A key goes to that one, whichever it was judged for: so it may go only if Windows names
the same field. `PROOF` is a checkout with proof/apps built.

  claims.py wpf [ROUNDS]    the field "Claims" always says it, and lies deeper, so it is the one that is believed; the cursor is in "Full name"

That no key arrives in "Full name" is also so if the click never puts the cursor there. Only the same run with the mend taken out shows that it does, and has to be red: this one counts only beside that.
"""
import collections, os, pathlib, re, sys, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_CLAIMS"] = os.environ["THIRDHAND_TRACE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 8
c = mcp.start(full=True); app = check.App(NAME); person = clicks.Person(); ends = collections.Counter()
try:
    person.front()
    for n in range(ROUNDS):
        for meant, other in (("Full name", "Claims"), ("Claims", "Full name")):
            look = c.look(app.id)[2]; at = here.TRACE.stat().st_size if here.TRACE.exists() else 0
            before = len(app.rows()); ok, out, ms = c.act(app.id, ("click", meant), ("press", "z")); time.sleep(.3)
            there = [r["control"] for r in app.rows()[before:] if r["what"] == "key there"]; ends[f"{meant}: {there[0] if there else 'nowhere'}"] += 1
            steps = re.findall(r"^[0-9]+[.] .{0,170}", out, re.M); print(f"       the cursor was put into {meant}, the key arrived in {there or 'nothing'}, {ms} ms: {steps}", flush=True)
            print(f"         a look took {look} ms", *[l for l in here.TRACE.read_bytes()[at:].decode("utf8", "replace").splitlines() if l.startswith(("TRY", "FRONT"))], sep="\n         ", flush=True)
finally: app.close(); person.p.kill(); mcp.stop()
print(f"{NAME}: {dict(ends)}")
# With the cursor in the one that always claims it, both agree, and the key has to arrive: else this shows only that none goes. A click
# can find no time in front, so not in every round.
bad = [name for name, good in (("no key arrives in a field it wasn't judged for", not ends["Full name: Full name"]), ("a key arrives where both agree", ends["Claims: Claims"] * 2 >= ROUNDS)) if not (print("ok  " if good else "FAIL", name) or good)]
sys.exit(bool(bad))
