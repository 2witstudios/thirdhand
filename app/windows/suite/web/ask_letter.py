"""A trial: at Ask, a click on a page's button that the person allows, then a letter: what they are asked, and what the agent hears. ask_letter.py chrome|edge"""
from drawing import *
test = Page(sys.argv[1], "outer?none")
try:
    for says in ("no", "yes"):
        c = mcp.start(chat=True); c.caller = {"agent": "a1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}], "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}]}
        for step, answer in ((("click", "Outer button"), "yes"), (("press", "z"), says), (("press", "enter"), says)):
            c.says = answer; c.asked.clear(); ok, out, ms = c.act(test.app, step)
            print(f"SUM {sys.argv[1]} {step}, they say {answer}: worked {ok}, {ms} ms\n   asked: {[q for q, _, _ in c.asked]}\n   told: {out.split('Window now')[0][:500]!r}", flush=True)
            if step[0] == "click": print("   the cursor in the look:", [l.strip() for l in c.look(test.app)[1].splitlines() if "cursor" in l or "Outer button" in l], flush=True)
finally: mcp.stop(); test.w.close()
