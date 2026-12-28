"""Measure: a second key that borrows the front after the first one did, and the order of the windows after each. Somebody types in the first of their two
windows, with pauses. usage: twice.py APP ROUNDS"""
import collections, json, os, pathlib, subprocess, sys, time
import here, mcp
from three import Three, u
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ.update(PROOF_WINDOW="bound", PROOF_BOUND="field")
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
APP, ROUNDS = sys.argv[1], int(sys.argv[2])
WAYS = {"apart": [[("type", "City", "{}")], [("press", "ctrl+s")], [("press", "x")], [("press", "ctrl+s")]],
        "one call": [[("type", "City", "{}"), ("press", "ctrl+s")], [("press", "x"), ("press", "ctrl+s")]],
        "front": [[("type", "City", "{}")], [("front",)], [("press", "ctrl+s")]]}
c = mcp.start(full=True); app = check.App(APP); three = Three(u.FindWindowW(None, f"Proof {APP}")); said, order, saves = (collections.defaultdict(collections.Counter) for _ in "123")
person = subprocess.Popen([here.WITNESS, "400", "0.08", "1.8"], stdout=subprocess.PIPE, text=True); person.stdout.readline(); app.began = time.time(); time.sleep(.5); theirs = u.GetForegroundWindow()
try:
    for n in range(ROUNDS):
        for way, calls in WAYS.items():
            before = len(app.rows())
            for i, steps in enumerate(calls):
                if w := three.lay(theirs): print("NOT LAID", way, i, w)
                for tries in range(5):
                    ok, out, _ = c.act(app.id, *[tuple(a.format(f"Porto {n}") for a in s) for s in steps])
                    if "Try again in a few seconds" not in out: break
                    time.sleep(1)
                time.sleep(1); name = f"{way}, {i + 1}: {' + '.join(' '.join(s[::2] if s[0] == 'type' else s) for s in steps)}"; first = "ok" if ok else next((l for l in out.splitlines() if "FAILED" in l or "keeps changing" in l), out[:200])
                said[name][first[:260]] += 1; order[name][" > ".join(three.now())] += 1
                if not n: print(f"=== {name}\n{out[:900]}\n", flush=True)
            time.sleep(.3); saves[way][str([r["value"]["city"].replace(f"Porto {n}", "Porto N") for r in app.rows()[before:] if r["what"] == "saved"])] += 1
    print("their front at the end:", u.GetForegroundWindow() == theirs, "; person still typing:", person.poll() is None)
finally: three.close(); person.kill(); app.close(); mcp.stop()
for title, of in ("said", said), ("order, topmost first", order), ("saved", saves):
    print(f"\n## {APP}: {title}")
    for k, v in of.items(): print(f"  {k}: {dict(v)}")
