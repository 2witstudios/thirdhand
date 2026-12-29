"""Rows far down in a list that makes only those in view: the agent clicks each by the ref a look gave it. The app's own log says which was chosen.
The wanted one has to be, and never another. In WPF and WinUI the list also changes between the look and the click, or has two rows of one name: then it is the
judged one or a refusal. `PROOF` is a checkout with proof/apps built.

  rows.py APP [TRIES]     win32, winforms, wpf or winui
"""
import collections, os, pathlib, random, re, sys, tempfile, time
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, TRIES = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 20
CHANGES = pathlib.Path(tempfile.mkdtemp()) / "changes"
c, seen, wrong, said = mcp.start(full=True), collections.Counter(), [], collections.Counter()
pick = random.Random(5); app = None; row = 1001
def changes(app, what):
    before = len(app.rows()); CHANGES.with_suffix(".new").write_text(what); os.replace(CHANGES.with_suffix(".new"), CHANGES); end = time.time() + 3
    while not (heard := any(r["what"] in ("list", "list waits") for r in app.rows()[before:])) and time.time() < end: time.sleep(.01)
    return heard
def changing(n, how, row):
    """What the list does, before the look and after it, which of the rows of that name is clicked, and which it has to be."""
    first, then, nth, mark = {"another in its place": ("", "other", 0, None), "one of its name comes before it": ("", "twin", 0, "own"), "the first of two": ("twin", "", 0, "twin"),
        "the second of two": ("twin", "", 1, "own"), "the second, and the first goes": ("twin", "gone", 1, "own"), "a twin comes as it scrolls": ("", "scrolls", 0, "own"), "it is called something else": ("", "called", 0, None)}[how]
    app = check.App(NAME); want = f"Parcel {row}"; mark = want if mark == "own" else mark; what = f"{how}, {row}, round {n}"
    try:
        there = not first or changes(app, f"{first} {row}"); refs = re.findall(rf'\[(e\d+)\] row "{want}"', c.look(app.id)[1]); there = there and (not then or changes(app, f"{then} {row}"))
        if not there or len(refs) != 1 + bool(first): wrong.append(f"{what}: this shows nothing: {refs}"); return
        before = len(app.rows()); began = time.time(); ok, out, _ = c.act(app.id, ("click", refs[nth])); time.sleep(.5); got = [r["value"] for r in app.rows()[before:] if r["what"] == "selected"]
        # With a list that stays as it is, nothing is refused: two of one name are ordinary. An app can also keep silent about a row that is gone: then the agent hears that too.
        right = got == [mark] or bool(then) and not got and (not ok or "app stopped answering" in out); seen[how, "the judged one" if got == [mark] else "ANOTHER" if got else "refused" if not ok else "nothing chosen, and told as not known" if "app stopped answering" in out else "SAID DONE, NOTHING CHOSEN"] += 1
        print(f"{what}: chosen {got}, {'done' if ok else 'refused'}: {out.splitlines()[1][:200] if len(out.splitlines()) > 1 else out[:200]}", flush=True)
        if how == "another in its place": [print(f"     TRACE {float(l.split(' ', 1)[0]) - began:.3f} s: {l.split(' ', 1)[1]}", flush=True) for l in here.TRACE.read_text("utf8", errors="replace").splitlines() if l[:9].isdigit() and float(l.split(' ', 1)[0]) >= began]
        if how.endswith("scrolls") and not any(r["what"] == "list" for r in app.rows()[before:]): wrong.append(f"{what}: it didn't scroll, so this shows nothing")
        if not right: wrong.append(f"{what}: chosen {got}, and it had to be {mark}: {out[:500]}")
    finally: app.close()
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
    if NAME in ("wpf", "winui"):
        if app: app.close()
        app = None; os.environ["PROOF_CHANGES"] = str(CHANGES)
        for n in range(3):
            for how in ("another in its place", "one of its name comes before it", "the first of two", "the second of two", "the second, and the first goes"):
                for row in (1003, 1150): changing(n, how, row)
            changing(n, "a twin comes as it scrolls", 1150); changing(n, "it is called something else", 1003)
        # A refusal is right each time in these, but not every time.
        wrong += [f"{how}: the judged one was never chosen" for how in ("one of its name comes before it", "the second, and the first goes", "a twin comes as it scrolls") if not seen[how, "the judged one"]]
finally:
    if app: app.close()
    mcp.stop()
print(f"RESULT {NAME}: {TRIES} rows, {dict(seen)}; {dict(said)}")
for w in wrong[:4]: print("FAIL", w)
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
