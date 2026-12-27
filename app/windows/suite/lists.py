"""Throwaway: the page's form over and over, with what each read saw, until time is up."""
import json, os, pathlib, sys, time, subprocess
import here, mcp
from here import OUT
sys.path.append(str(pathlib.Path(__file__).parent / "web"))
from web import Web
T = pathlib.Path("C:/thirdhand-trace.txt"); who = True
c = mcp.start(full=True); w = Web(); a = str(w.pid); n = 0; bad = 0; end = time.time() + 330; c.look(a); times = []
while time.time() < end:
    n += 1; T.unlink(missing_ok=True)
    want = {"version": f"1.{n}", "notes": f"Faster.\nFixes {n}.", "description": f"Run {n}.\nÜber alles", "category": ("Utilities", "Developer Tools")[n % 2], "build": ("41", "43")[n % 2]}
    k = subprocess.Popen([here.WITNESS, "2.2", "0.04", "0.04"], stdout=subprocess.PIPE, text=True) if who else None
    if k: k.stdout.readline()
    ok, out, ms = c.act(a, ("type", "Version", want["version"]), ("type", "What's new", want["notes"]), ("type", "Description", want["description"]), ("choose", "Category", want["category"]), ("choose", "Build", want["build"]), ("click", "Save draft"))
    time.sleep(.4); held = {x: (w.state["saved"] or {}).get(x) for x in want}; times.append(ms)
    if T.exists(): [print('ASKED', n, l[8:200], flush=True) for l in T.read_text('utf-8').splitlines() if 'ASKED AGAIN' in l]
    if ok and T.exists() and 'NEW NUMBER' in (x := T.read_text('utf-8')): print('SURVIVED', n, x[-3000:], flush=True)
    if not ok or held != want:
        bad += 1; print("FAILED", n, ms, out.replace("\n", " | ")[:1500]); print(T.read_text("utf-8")[-14000:] if T.exists() else "no trace")
        print("page:", w.state.get("build"), [(e["t"], e["on"]) for e in w.state["events"]][-8:], flush=True)
        # Does the next one fail as well, before the page is loaded anew?
        ok2, out2, _ = c.act(a, ("choose", "Build", "42")); print("AGAIN", ok2, out2.replace("\n", " | ")[:300], flush=True)
        c.act(a, ("click", "Reload"), ("wait", "Version")); time.sleep(1); c.look(a)
        if bad > 9: break
    if k: k.wait()
print(f"RESULT {bad} of {n} failed; witness {who}; ms", sorted(times)[len(times)//2], max(times)); w.close(); mcp.stop()
