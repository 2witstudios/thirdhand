"""An app that takes a text only once its field is left (Leave and Validating in Windows Forms; a binding in WPF, whose default is LostFocus). An agent writes in
it from behind and presses Save, in one call or in two; the app's window was never active, or once. Counted: what was saved, and what the agent was told.
`PROOF` is a checkout with proof/apps built.  usage: kept.py ROUNDS APP...
"""
import collections, os, pathlib, sys, time
import here, mcp
from order import Order, switch_to, u
from typist import title
if "CI" not in os.environ: sys.exit("this takes the front and the pointer. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
ROUNDS, table, shown = int(sys.argv[1]), collections.defaultdict(collections.Counter), set()
c = mcp.start(full=True); silent = []
try:
    for name in sys.argv[2:]:
        for n in range(ROUNDS):
            for active in (False, True):
                for calls in (1, 2):
                    app = check.App(name); window = u.FindWindowW(None, f"Proof {name}"); order = Order(window); want = f"ada{n}@example.com"
                    try:
                        if active: switch_to(window); time.sleep(.4)
                        was = title(); order.leave(); at = title(); fronts = [r["what"] for r in app.rows()].count("front")
                        text, save = [("type", "Full name", "Ada"), ("type", "Email", want)], ("click", "Save")
                        outs = [c.act(app.id, *text, save)[1]] if calls == 1 else [c.act(app.id, *text)[1], c.act(app.id, save)[1]]
                        row = app.told("saved"); saved = row["value"] if row else None; out = outs[-1]
                        if at != "Else" or active != bool(fronts): got = f"SHOWS NOTHING: {was!r}, then {at!r} in front, {fronts} times active"
                        elif saved is None: got = "not pressed, told" if "Nothing was pressed" in out else "NOT SAVED: " + out[:200]
                        else:
                            right = saved["email"] == want and {saved["kept"], saved.get("valid", want)} == {want}
                            told = " and ".join(w for w, o in zip(("told with the text", "told with Save") if calls == 2 else ("told",), outs) if "look at what it saved" in o)
                            got = f"{'saved right' if right else 'saved OLD'}, {told or 'not told'}"
                            if not right and not told: silent.append((name, active, calls, saved, outs))
                        key = f"{name} | {'active once' if active else 'never active'} | {calls} call{'s' * (calls > 1)}"; table[key][got] += 1
                        if (key, got) not in shown: shown.add((key, got)); print(f"--- {key}: {got}: {saved}\n" + "\n...\n".join(o[:1100] for o in outs), flush=True)
                    finally: order.close(); app.close()
finally: mcp.stop()
print("| App | Its window | In | What came of it |\n|---|---|---|---|")
for key, got in table.items(): print(f"| {key} | {'; '.join(f'{k}: {v}' for k, v in got.most_common())} |")
print(f"SAVED OLD AND TOLD OK: {len(silent)}")
sys.exit(bool(silent))
