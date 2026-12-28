"""Measure: a dialog of the toolkit's own, shown while the app is told that a box is ticked."""
import os, pathlib, subprocess, sys, time
import here, mcp
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ.update(PROOF_ASKS="1", PROOF_OWN="1")
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
c = mcp.start(full=True)
for n in range(4):
    app = check.App(sys.argv[1]); app.began = time.time()
    try:
        _, seen, tick = c.act(app.id, ("click", "Ask")); _, look, looked = c.look(app.id); _, pressed, press = c.act(app.id, ("click", "Yes")); app.told("said")
        _, after, last = c.look(app.id)
        print(f"OWN {sys.argv[1]}: tick {tick} ms, shows it {'Delete these files?' in seen}; look {looked} ms, shows it {'Delete these files?' in look}; press {press} ms; the app: {[(r['what'], r['value']) for r in app.rows() if r['control'] == 'Ask']}; look after {last} ms; fronts {app.fronts(app.began)}", flush=True)
        if not n: print(seen[:900], "\n---\n", look[:900], "\n---\n", pressed[:500], flush=True)
    finally: app.close()
mcp.stop()
