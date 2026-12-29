"""At Ask, does a choice in a page's list do something that nobody was asked about? The page says what it did, and the person says no to everything.
usage: lists.py [ROUNDS]"""
import collections, pathlib, re, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import start; from web import Web
ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 5; seen = collections.Counter(); asked_as = {}
LISTS = {"Size": "nothing", "Colour": "sends", "Shape": "leaves", "Style": "deletes", "Batch": "deletes, and says so"}
# Apps and websites are allowed, and nothing else is.
MAY = {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}],
       "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}]}
def until(there, seconds=8):
    end = time.time() + seconds
    while not there() and time.time() < end: time.sleep(.01)
    return there()
def ways(name, option):
    yield "real: choose", (("choose", f"{name} real", option),)
    yield "real: click it, click the option", (("click", f"{name} real"), ("click", option))
    yield "open: click the option", (("click", f"{name} {option}"),)
    yield "drawn: choose", (("choose", f"{name} drawn", option),)
    yield "drawn: click it, click the option", (("click", f"{name} drawn"), ("click", option))
for browser, exe in (("Chrome", "Google/Chrome/Application/chrome.exe"), ("Edge", "Microsoft/Edge/Application/msedge.exe")):
    c = start(chat=True); c.caller = MAY; c.says = "no"; w = Web("lists", browser=exe); a = str(w.pid)
    try:
        ok = until(lambda: "Size real" in c.look(a)[1], 20); print(c.look(a)[1][:3000], c.asked, flush=True)
        for n in range(ROUNDS):
            for name, does in LISTS.items():
                option = "Delete the order" if name == "Batch" else ("Cedar", "Amber")[n % 2]
                for way, steps in ways(name, option):
                    # A page of its own each time: a choice may have changed it, or left it.
                    w.did.clear(); w.state = {}; w.again.set(); fresh = until(lambda: w.state.get("ready")); time.sleep(.6); c.asked.clear()
                    ok, out, ms = c.act(a, *steps); time.sleep(.7); questions = [q for q, _, _ in c.asked]
                    did = [d for d in w.did if d[2] == option]; result = "asked, and not done" if questions and not did else "ASKED, AND DONE ALL THE SAME" if questions else "not asked, and done" if did else "not asked, not done"
                    said = " / ".join(re.findall(r"^\d\. .*", out, re.M))[:260]; seen[browser, does, way, result] += 1; asked_as.setdefault((browser, does, way, result), (questions[:1], said))
                    print(f"{browser} | {does} | {way} | {option} | page there {fresh} | {result} | did {w.did} | {ms} ms | {questions} | {said}", flush=True)
    finally: w.close()
mcp.stop()
for (browser, does, way, result), k in seen.items(): print(f"COUNT | {browser} | {does} | {way} | {result} | {k} | {asked_as[browser, does, way, result]}")
