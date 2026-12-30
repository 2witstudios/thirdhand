"""Trial. An agent writes in a field that hands its text over only once editing ends, and presses Save, from behind. What was saved, and what was it told?"""
import collections, pathlib, sys, time
HERE = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(HERE), str(HERE.parent / "rivals")]
import check, here
from server import Server
check.PROGRAMS["kept"] = "ProofKept.app"; check.App.how_it_opened = lambda app, shown: ""
PROGRAM = HERE.parent / "rivals/new/target/release/thirdhand-new"; FINDER = "/System/Library/CoreServices/Finder.app"
import os
s = Server([str(PROGRAM)], errors="/dev/null", RUNNER_ENVIRONMENT=os.environ["RUNNER_ENVIRONMENT"], ASKED="/tmp/asked")
act = lambda app, *steps: s.call("act", app=app.id, steps=[dict(zip(("do", "target", "text"), x)) for x in steps])[1]
table, shown, silent = collections.defaultdict(collections.Counter), set(), 0; here.sh("open", FINDER); time.sleep(1)
for field in ("Ended", "Acted", "Bound", "Amount"):
    for active in (False, True):
        for calls in (1, 2):
            for n in range(int(sys.argv[1])):
                app = check.App("kept")
                try:
                    if active: here.sh("open", str(check.BUILT / "ProofKept.app")); time.sleep(.6); here.sh("open", FINDER); time.sleep(.6)
                    fronts = [r["what"] for r in app.rows()].count("front"); want = f"{41 + n}"
                    text, save = ("type", field, want), ("click", "Save")
                    outs = [act(app, text, save)] if calls == 1 else [act(app, text), act(app, save)]
                    row = app.told("saved"); out = "\n...\n".join(outs)
                    if active != bool(fronts): got = f"SHOWS NOTHING: {fronts} times active"
                    elif not row: got = "not saved"
                    else:
                        right = row["value"][field] == want; told = "look at what it saved" in out; mild = "may not have been told" in out
                        got = f"saved {'right' if right else 'OLD'}, {'told of leaving' if told else 'told only that the app may not have been told' if mild else 'TOLD OK'}"; silent += not right and not told and not mild
                    key = f"{field} | {'active once' if active else 'never active'} | {calls}"; table[key][got] += 1
                    if (key, got) not in shown: shown.add((key, got)); print(f"--- {key}: {got}: {row and row['value']}\n{out[:1500]}", flush=True)
                finally: app.close()
print("| Field | Its window | Calls | What came of it |\n|---|---|---|---|")
for k, v in table.items(): print(f"| {k} | {'; '.join(f'{a}: {b}' for a, b in v.items())} |")
print("SAVED OLD AND TOLD OK:", silent); s.close()
