"""Two fields say at once that they have the cursor, and only one has it. A key goes to that one, whichever it was judged for: so it may go only if Windows names
the same field. `PROOF` is a checkout with proof/apps built.

  claims.py wpf [ROUNDS]    the field "Claims" always says it, and lies deeper, so it is the one that is believed; the cursor is in "Full name"

That no key arrives in "Full name" is also so if the click never puts the cursor there. Only the same run with the mend taken out shows that it does, and has to be red: this one counts only beside that.
"""
import collections, os, pathlib, re, sys, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_CLAIMS"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 8
c = mcp.start(full=True); app = check.App(NAME); person = clicks.Person(); ends, stood = collections.Counter(), collections.Counter()
try:
    person.front()
    for n in range(ROUNDS):
        for meant, other in (("Full name", "Claims"), ("Claims", "Full name")):
            before = len(app.rows()); ok, out, ms = c.act(app.id, ("click", meant), ("press", "z")); time.sleep(.3)
            who = here.sh("powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient,UIAutomationTypes; [Windows.Automation.AutomationElement]::FocusedElement.Current.Name").stdout.strip()
            there = [r["control"] for r in app.rows()[before:] if r["what"] == "key there"]; ends[f"{meant}: {there[0] if there else 'nowhere'}"] += 1; stood[meant] += who == meant and "FAILED: click" not in out
            print(f"       the cursor was put into {meant}, the key arrived in {there or 'nothing'}, {ms} ms, Windows names {who!r}: {re.findall(r"^[0-9]+[.] .{0,170}", out, re.M)}", flush=True)
finally: app.close(); person.p.kill(); mcp.stop()
print(f"{NAME}: {dict(ends)}; the cursor stood where it was meant: {dict(stood)}")
# With the cursor in the one that always claims it, both agree, and the key has to arrive: else this shows only that none goes. A click there can leave the cursor where it was,
# as the field says that it has it already, or find no time in front: such a round shows nothing.
bad = [name for name, good in (("no key arrives in a field it wasn't judged for", not ends["Full name: Full name"]), ("a key arrives where both agree", ends["Claims: Claims"] >= stood["Claims"] > 1)) if not (print("ok  " if good else "FAIL", name) or good)]
sys.exit(bool(bad))
