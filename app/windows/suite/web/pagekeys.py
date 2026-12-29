"""How many of an agent's keys arrive in a page, and whether any of the person's is lost or goes astray meanwhile. The page and the person's window write
down what they get. The person is idle, or types in bursts with pauses and doesn't look whose window is in front.  usage: pagekeys.py chrome|edge idle|types ROUNDS"""
import collections, pathlib, random, re, subprocess, sys, threading, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import clicks, mcp
from mcp import start; from web import Web
u = clicks.u; browser, how, ROUNDS = sys.argv[1], sys.argv[2], int(sys.argv[3]); when = random.Random(11)
KEYS = {"x": "x", "return": "Enter", "ctrl+v": "ctrl+v", "escape": "Escape", "down": "ArrowDown"}; seen, typed, saw = collections.Counter(), [], {}
class Types(threading.Thread):
    """Eight letters, some ten a second, and a pause of 1.2 to 2.5 s. Never an x or a v: those are the agent's."""
    def __init__(self): super().__init__(daemon=True); self.on = True; self.start()
    def run(self):
        while self.on:
            for _ in range(8):
                key = ord(when.choice("ABCDEFGHIJKLMNOPQRSTUW")); typed.append((time.time(), key)); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0); time.sleep(.07)
            time.sleep(when.uniform(1.2, 2.5))
subprocess.run(["clip"], input=b"pasted", check=True)
c = start(full=True); w = Web("pagekeys", browser={"chrome": "Google/Chrome/Application/chrome.exe", "edge": "Microsoft/Edge/Application/msedge.exe"}[browser]); a = str(w.pid); person = clicks.Person()
try:
    end = time.time() + 20
    while "Words" not in c.look(a)[1] and time.time() < end: time.sleep(.3)
    print(c.look(a)[1][:800], flush=True); print("theirs in front:", person.front(), flush=True); time.sleep(3); began = time.time(); w.did.clear(); types = Types() if how == "types" else None
    for n in range(ROUNDS):
        for key, name in KEYS.items():
            if u.GetForegroundWindow() != person.window: seen["(their window wasn't in front as the step began)"] += 1; person.front(); time.sleep(.3)
            before = len(w.did); ok, out, ms = c.act(a, ("click", "Words"), ("press", key)); time.sleep(.6)
            heard = [d for d in w.did[before:] if d[1] == "key" and d[2] == name]; press = next((l for l in out.splitlines() if re.search(r'press "', l)), out.splitlines()[0])
            sent = not re.search(r"FAILED|not run|No key was sent", out); r = "arrived" if len(heard) == 1 else f"ARRIVED {len(heard)} TIMES" if heard else "SENT, AND NOT ARRIVED" if sent else "not sent, and told so"
            if key == "ctrl+v" and heard and not any(d[1] == "paste" for d in w.did[before:]): r = "ARRIVED, AND NOTHING PASTED"
            seen[f"{key}: {r}"] += 1; text = re.sub(r"\d+ ms", "", press)[:260]; saw.setdefault((key, r, text), n)
            if r != "arrived": print(f"{n} {key}: {r}, {ms} ms, the page heard {w.did[before:]}: {out[:420]!r}", flush=True)
    if types: types.on = False; types.join()
    time.sleep(1); got = [s["value"] for s in person.said if s["what"] == "key" and s["at"] >= began]
finally: w.close(); person.p.kill(); mcp.stop()
theirs = [k for _, k in typed]; mine = set(KEYS.values()); astray = [d for d in w.did if d[1] == "key" and d[2] not in mine]
for k, v in sorted(seen.items()): print(f"COUNT | {browser} | {how} | {k} | {v}")
print(f"COUNT | {browser} | {how} | their keys: typed {len(theirs)}, in their window {len(got)}, all of them in order {got == theirs}, in the page {len(astray)}: {astray[:8]}")
for (key, r, text), n in saw.items(): print(f"SAID | {key} | {r} | first in round {n} | {text}")
