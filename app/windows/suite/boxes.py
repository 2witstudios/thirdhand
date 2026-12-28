"""An app asks something in a message box of the system's while it is told that a box is ticked. An agent has to see the question soon, press its answer once,
and go on after. Somebody types in another app all the while. The app's own record decides. `PROOF` is a checkout with proof/apps built.  usage: boxes.py APP...
"""
import json, os, pathlib, subprocess, sys, time
import here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_ASKS"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
ROUNDS, SOON = 5, 4000
c, wrong = mcp.start(full=True), []
print("| App | Tick, ms | Its answer shows the question | A look, ms | The answer pressed, ms | The app got | The next step, ms |\n|---|---|---|---|---|---|---|", flush=True)
try:
    for name in sys.argv[1:]:
        for n in range(ROUNDS):
            app = check.App(name); person = subprocess.Popen([here.WITNESS, "60", "0.2", "0.2"], stdout=subprocess.PIPE, text=True); person.stdout.readline(); app.began = time.time()
            try:
                time.sleep(.3); say = ("Yes", "No")[n % 2]; ticked, seen, tick = c.act(app.id, ("click", "Ask")); began = time.time(); look = c.look(app.id)[1]; looked = round(1000 * (time.time() - began))
                _, said, press = c.act(app.id, ("click", say)); got = app.told("said"); got = got and got["value"]; ok, out, after = c.act(app.id, ("type", "Email", "ada@example.com"))
                shows = [all(w in s for w in ('dialog "Check"', "Is that a town?", 'button "Yes"', 'button "No"')) for s in (seen, look)]; asked = sum(r["what"] == "asked" for r in app.rows())
                print(f"| {name} | {tick} | {'yes' if shows[0] else 'NO'} | {looked} | {press} | {got} | {after} |", flush=True)
                bad = [w for w, so in {f"asked {asked} times": asked != 1, "its answer doesn't show the question": not shows[0], "a look doesn't show it": not shows[1], f"the app got {got}, and {say} was pressed": got != say,
                    "the next step failed": not ok or not app.told("changed", "ada@example.com"), "too slow": max(tick, looked, press, after) > SOON, "its box is still shown": 'dialog "Check"' in out, "shown twice": look.count("Is that a town?") > 1,
                    f"came in front: {(came := [m for m in app.fronts(app.began) if 'witness' not in m])}": came}.items() if so]
                wrong += [f"{name}, round {n}: {w}: {seen[:500]} // {look[:400]} // {said[:300]} // {out[:300]}" for w in bad]
            finally: person.kill(); app.close()
finally: mcp.stop()
for w in wrong[:12]: print("FAIL", w)
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
