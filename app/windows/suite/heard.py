"""Whatever a receipt calls confirmed, the app has to have heard: by its own record, never by what its window shows. In a Windows
Forms app, step by step, while somebody types in front. `PROOF` is a checkout with proof/apps built.

  heard.py ROUNDS             each control so many times. Red if one is confirmed that the app didn't hear, or if one that is known to be told isn't confirmed
  heard.py ROUNDS --planted   the same with a list that shows what is chosen in it and doesn't tell its app. That one has to be found, and nothing else
"""
import collections, json, os, pathlib, re, subprocess, sys, time
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_WINDOW"] = "ways"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
ROUNDS, PLANTED = int(sys.argv[1]), "--planted" in sys.argv
TOLD, UNSURE = ("Name", "Note", "Plan", "Newsletter", "Weekly", "Monthly"), ("Letter",)  # a rich text box can show a text and not tell of it, so nothing is claimed
plans = ("Team", "Enterprise", "Free")
def step(name, n):
    if name in ("Plan", "Deaf"): return ("choose", name, plans[n % 3]), plans[n % 3]
    if name == "Newsletter": return ("click", name), n % 2 == 0
    if name in ("Weekly", "Monthly"): return ("click", name), True
    return ("type", name, f"{name} {n}"), f"{name} {n}"

c = mcp.start(full=True); app = check.App("winforms"); got, wrong, person = collections.defaultdict(collections.Counter), [], None
typed = arrived = 0
def person_done():
    global typed, arrived
    said = json.loads(person.stdout.readline()); person.wait(); typed += len(said["typed"]); arrived += len(said["arrived"])
    if said["typed"] != said["arrived"]: wrong.append(f"the person typed {said['typed']!r}, and {said['arrived']!r} arrived")
try:
    for n in range(ROUNDS):
        if person is None or person.poll() is not None:
            if person: person_done()
            person = subprocess.Popen([here.WITNESS, "20", "0.2", "0.2"], stdout=subprocess.PIPE, text=True); person.stdout.readline()
        for name in (*TOLD, *UNSURE, "City", *["Deaf"] * PLANTED):
            do, value = step(name, n); before = len(app.rows()); ok, out, ms = c.act(app.id, do); end = time.time() + 1
            what = "bound" if name == "City" else "changed"
            def heard(): return any((r["what"], r["control"], r["value"]) == (what, name, value) for r in app.rows()[before:])
            while not heard() and time.time() < end: time.sleep(.01)
            said = "confirmed" if re.search(r"^\d+\. confirmed:", out, re.M) else "sent" if "SENT, NOT CONFIRMED" in out else "failed"
            got[name][said, heard()] += 1
            if said == "failed": wrong.append(f"{name}, round {n}: {out[:300]}")
            if name != "City" and said == "confirmed" and not heard(): wrong.append(f"{name}, round {n}: confirmed, and the app never heard it: {out[:200]}")
            if name in TOLD and said != "confirmed" or name in UNSURE and said == "confirmed": wrong.append(f"{name}, round {n}: {said}: {out[:200]}")
        # What a bound field got only later: a step that goes elsewhere hands it over.
        before = len(app.rows()); c.act(app.id, ("type", "City", f"Porto {n}"), ("click", "Save")); time.sleep(.2); rows = app.rows()[before:]
        got["City, then Save"]["done", any((r["what"], r["value"]) == ("bound", f"Porto {n}") for r in rows)] += 1
finally:
    if person: person_done()
    app.close(); mcp.stop()
print("| Control | The receipt | The app heard it | Times |\n|---|---|---|---|")
for name, of in got.items():
    for (said, heard), n in of.items(): print(f"| {name} | {said} | {'yes' if heard else 'NO'} | {n} |")
if typed < ROUNDS: wrong.append(f"the person typed only {typed} keys: this shows nothing of them")
print(f"{arrived} of the person's {typed} keys arrived"); print(*(f"FAIL {w}" for w in wrong[:20]), sep="\n"); print(f"{len(wrong)} wrong")
if PLANTED:
    caught = bool(wrong) and all(w.startswith("Deaf") for w in wrong); print("the list that doesn't tell was caught, and nothing else" if caught else "FAIL it should be red for the planted list, and for nothing else"); sys.exit(not caught)
sys.exit(bool(wrong))
