"""When does one of the simulated person's apps get a second window, and what is it? First the person alone, then with thirdhand filling in forms behind them."""
import json, os, pathlib, subprocess, sys, threading, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/witness"), str(ROOT / "proof/apps")]
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens windows and types: only on a hosted machine")
import drive
from mcp import Client, start
OUT = ROOT / "proof/out/extra"; said = []
eye = subprocess.Popen([ROOT / "build/popup", "extras", OUT], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); eye.stdout.readline()
def listen():
    for l in eye.stdout: said.append(l.rstrip())
threading.Thread(target=listen, daemon=True).start()

def show(name, report):
    """What was seen, and what the person and the agent were doing, in one order. Of the typing, only the first key after something else."""
    print(f"=== {name}: ok {report['ok']}", flush=True); time.sleep(.3); all, last, at = [], "", 0.0
    for l in said:
        if l[:1].isdigit(): at = float(l.split()[0]); all.append((at, "   " + l.split(" ", 1)[1]))
        else: o = json.loads(l); all += [(at + .0001, f"      {k}: {w}") for k in ("server", "app") for w in o[k]]
    said.clear()
    for ms, what in report["record"]:
        key = "key" in what and "did" in what
        if what.startswith("got") and "focus" not in what or key and last == "key": continue
        last = "key" if key else what; all.append((report["began"] / 1e6 + ms / 1000, what))
    for t, what in sorted(all, key=lambda x: x[0]): print(f"{t - report['began'] / 1e6:8.3f} {what}")

for seed in (1, 6):
    w = drive.Witness(seed); w.step("nobody else"); w.rounds.wait(60); show(f"alone, seed {seed}", w.end()); w.p.kill(); time.sleep(.5)
start(refuse_all=True); c = Client(); page = drive.App("web")
for seed in (1, 4): show(f"with thirdhand, seed {seed}", drive.run(c, seed, page)[0])
page.close(); eye.kill()
