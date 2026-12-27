"""Can the person's second window be put back over Chrome's, if its app has never been in front? Three windows over each other: two of
the witness's, the first of them in front, and Chrome's. Chrome's is raised, then the second, then the first, as after a list was open."""
import json, os, pathlib, shutil, subprocess, sys, tempfile, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path.insert(0, str(ROOT / "bench"))
import here
from here import sh
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens windows and clicks: only on a hosted machine")
TOOL, DESK = ROOT / "build/popup", ROOT / "proof/witness/target/release/witness"
tool = lambda *a: json.loads(sh(TOOL, *a).stdout or "{}")

class Desk:
    def __init__(self, name, x):
        self.p = subprocess.Popen([DESK, "desk", name, str(x), "90"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1); self.pid = self.p.pid
        for line in self.p.stdout:
            if "inside" in line: self.at = json.loads(line)["inside"]; break
    def top(self): self.p.stdin.write("on top\n")
    def click(self): tool("click", self.at[0] + 30, self.at[1] + 30); time.sleep(.7)

def main():
    profile = tempfile.mkdtemp(prefix="proof-"); chrome, back = here.chrome_up(profile, "data:text/html,a page"); time.sleep(6); back(); time.sleep(1); c = chrome()
    for used, way in [(u, w) for _ in range(3) for w in ("waiting", "at once", "main") for u in ("never in front", "was in front once")]:
        one, two = Desk("left", 60), Desk("right", 420); time.sleep(.5); two.top(); time.sleep(.2); one.top(); time.sleep(.3)
        if used != "never in front": two.click()
        one.click(); names = {one.pid: "first", two.pid: "second", c: "Chrome"}
        def seen(): o = tool("order"); return [names[p] for p in o["order"] if p in names], names.get(o["in front"], o["in front"])
        said = [("before", *seen())]
        for pid in (c, two.pid, one.pid):
            answer = tool("lift", pid, *(["main"] if way == "main" and pid == two.pid else []))
            if way != "at once": time.sleep(.4)
            said.append((f"raised {names[pid]}: {answer}", *seen()))
        time.sleep(1); end = seen(); print("RIGHT" if end[0][:3] == ["first", "second", "Chrome"] else "WRONG", f"| second {used} | {way} | in the end {end}", *said, sep="\n      ", flush=True)
        for d in (one, two): d.p.kill(); d.p.wait()
        time.sleep(.5)
    here.chrome_down(profile); time.sleep(1); shutil.rmtree(profile, ignore_errors=True)
main()
