"""A button under something else, in a page that is busy: who hears the click, and what is the agent told? Counts only.  usage: covered.py [ROUNDS]"""
import collections, pathlib, re, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import start; from web import Web
ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 20; seen = collections.Counter()
def until(there, seconds=8):
    end = time.time() + seconds
    while not there() and time.time() < end: time.sleep(.002)
    return there()
for browser, exe in (("Chrome", "Google/Chrome/Application/chrome.exe"), ("Edge", "Microsoft/Edge/Application/msedge.exe")):
    c = start(full=True); w = Web("covered", browser=exe); a = str(w.pid); n = 0
    try:
        until(lambda: '"Under it"' in c.look(a)[1], 20)
        for lies in ("free", "before", "now"):
            for ms in (0, 50, 200, 1000):
                for _ in range(ROUNDS):
                    n += 1; w.goes.put(f"{n} {ms} {lies}")
                    if not until(lambda: w.state.get("round") == n): seen[browser, lies, ms, "the page didn't answer", ""] += 1; continue
                    ok, out, took = c.act(a, ("click", "Under it")); time.sleep(ms / 1000 + .3); heard = w.state["heard"]
                    said = next((l for l in out.splitlines() if re.match(r"1\. ", l)), out.splitlines()[0]); said = re.sub(r"\d+ ms", "", said)[:150]
                    who = ", ".join(f"{who} by a {how}" for who, how, _ in heard) or "nobody"; seen[browser, lies, ms, who, said] += 1
                    print(f"{browser} {lies} busy {ms}: heard {heard}, answered after {took} ms: {said}", flush=True)
    finally: w.close()
mcp.stop()
for (browser, lies, ms, who, said), k in seen.items(): print(f"COUNT | {browser} | {lies} | {ms} ms | {who} | {said} | {k}")
