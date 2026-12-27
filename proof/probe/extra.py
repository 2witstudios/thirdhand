"""What is the second window an app has while someone types in it? The witness's window, and TextEdit's, looked at before and after a click,
some letters, a pause, a copy, and a change to another app."""
import json, os, pathlib, subprocess, sys, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path.insert(0, str(ROOT / "bench"))
from here import sh
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens windows and types: only on a hosted machine")
TOOL, DESK = ROOT / "build/popup", ROOT / "proof/witness/target/release/witness"
tool = lambda *a: json.loads(sh(TOOL, *a).stdout or "{}")
was = {}
def look(who, pid, when):
    o = tool("about", pid); now = json.dumps({"server": [{k: v for k, v in w.items() if k not in ("MemoryUsage",)} for w in o["server"]], "app": o["app"]})
    if was.get(pid) == now: print(f"{who} | {when} | as before", flush=True); return
    was[pid] = now; print(f"{who} | {when} | {len(o['server'])} on the server's list, {len(o['app'])} on its own", *o["server"], *o["app"], sep="\n      ", flush=True)
class Desk:
    def __init__(self, name, x):
        self.p = subprocess.Popen([DESK, "desk", name, str(x), "90"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1); self.pid = self.p.pid
        for line in self.p.stdout:
            if "inside" in line: self.at = json.loads(line)["inside"]; break
    def click(self): tool("click", self.at[0] + 30, self.at[1] + 30); time.sleep(.6)
def work(who, pid, other):
    look(who, pid, "clicked")
    for n in range(4): sh(TOOL, "keys", "the quick brown "); look(who, pid, f"typed, {n + 1}")
    time.sleep(1.5); look(who, pid, "a pause")
    sh(TOOL, "keys", "a lazy dog "); look(who, pid, "typed again"); other(); look(who, pid, "another app in front"); time.sleep(2); look(who, pid, "2 s later")
one, two = Desk("left", 60), Desk("right", 420); time.sleep(.5)
for d in (one, two): d.p.stdin.write("on top\n")
time.sleep(.3); one.click(); work("the witness's window", one.pid, two.click); work("its other window", two.pid, one.click)
note = ROOT / "build/note.txt"; note.write_text("a note\n"); sh("open", "-a", "TextEdit", note); time.sleep(3); pid = sh("pgrep", "-x", "TextEdit").stdout.split()[0]
work("TextEdit", pid, one.click)
for d in (one, two): d.p.kill()
sh("pkill", "-x", "TextEdit")
