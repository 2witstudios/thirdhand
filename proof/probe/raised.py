"""Do the person's windows come back in order after an app's list was open behind them, if one's app has never been in front? Four windows
over each other: two of the witness's, the first of them in front, then Chrome's, then the app's with the list. By each way, three times."""
import json, os, pathlib, shutil, subprocess, sys, tempfile, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/apps")]
import here
from here import sh
from mcp import Client, start
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens windows and clicks: only on a hosted machine")
TOOL, DESK, APP = ROOT / "build/popup", ROOT / "proof/witness/target/release/witness", ROOT / "build/proof/ProofAppKit.app"
tool = lambda *a: json.loads(sh(TOOL, *a).stdout or "{}")

class Desk:
    def __init__(self, name, x):
        self.p = subprocess.Popen([DESK, "desk", name, str(x), "90"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1); self.pid = self.p.pid
        for line in self.p.stdout:
            if "inside" in line: self.at = json.loads(line)["inside"]; break
    def top(self): self.p.stdin.write("on top\n")
    def click(self): tool("click", self.at[0] + 30, self.at[1] + 30); time.sleep(.6)

def once(used, way, chrome):
    one, two = Desk("left", 60), Desk("right", 420); time.sleep(.6); two.top(); time.sleep(.2); one.top(); time.sleep(.2)
    if used == "once in front": two.click()
    one.click(); log = ROOT / "build/raised.jsonl"; log.unlink(missing_ok=True); sh("open", "-g", "-n", APP, "--args", "appkit", log); time.sleep(1.2)
    app = next(int(l.split()[0]) for l in sh("ps", "-axo", "pid=,command=").stdout.splitlines() if str(log) in l and "/MacOS/" in l)
    try:
        names = {one.pid: "first", two.pid: "second", chrome: "Chrome", app: "app"}
        say = lambda pids: [names[p] for p in pids if p in names]
        if way == "thirdhand":
            before, w = tool("order")["order"], subprocess.Popen([TOOL, "watch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); w.stdout.readline(); t = time.time()
            print("thirdhand:", *client.act(str(app), ("choose", "Plan", "Team"))[:2]); took = round((time.time() - t) * 1000); time.sleep(1)
            o = tool("order"); r = {"opened": True, "before": before, "end": o["order"], "in front": o["in front"], "took": took, "raises": [], "changes": json.loads(w.communicate()[0])["changes"]}
        else: r = tool("back", app, way, chrome, two.pid, one.pid)
        if not r: print("NOTHING", used, way); return
        before, end = say(r["before"]), say(r["end"]); fine = "NOT SET UP" if before != ["first", "second", "Chrome", "app"] or not r["opened"] else "RIGHT" if end == before else "people's right" if end[:2] == before[:2] else "WRONG"
        print(f"{fine} | second {used} | {way} | {r['took']} ms | before {before} | end {end} | in front {names.get(r['in front'], r['in front'])}")
        for x in r["raises"]: print("     ", {k: names.get(v, v) if k in ("raised", "brought forward") else say(v) if k.startswith("after ") else v for k, v in x.items()})
        print("      changes:", *(f"{c['ms']} {'list ' if c['list'] else ''}{'>'.join(say(c['order']))} ({names.get(c['in front'], c['in front'])})" for c in r["changes"]), sep="\n        ", flush=True)
    finally:
        for d in (one, two): d.p.kill(); d.p.wait()
        sh("kill", app); time.sleep(.5)

start(refuse_all=True); client = Client()
profile = tempfile.mkdtemp(prefix="proof-"); chrome, back = here.chrome_up(profile, "data:text/html,a page"); time.sleep(6); back(); time.sleep(1); c = chrome()
for _ in range(3):
    for way in ("thirdhand", "now", "again", "forward", "without", "front-first"):
        for used in ("never in front", "once in front"): once(used, way, c)
here.chrome_down(profile); time.sleep(1); shutil.rmtree(profile, ignore_errors=True)
