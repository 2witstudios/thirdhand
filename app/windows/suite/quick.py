"""Choices in quick succession, each checked by a separate look: an app can show a choice and still lose it."""
import json, os, pathlib, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import here
from here import APP, OUT
import mcp
from mcp import start
from web import Web
STATE = OUT / "quick-state.json"; PLANS = ["Free", "Enterprise", "Team yearly", "Free", "Team"]; KINDS = ["Developer Tools", "Utilities", "Games"]; c = start(full=True); bad = []
def check(name, wrong, runs, ms=()):
    print("FAIL" if wrong else "ok  ", f"{name}: {runs - len(wrong)} of {runs} right" + (f" (median {sorted(ms)[len(ms) // 2]} ms)" if ms else ""), flush=True)
    if wrong: bad.append(name); here.keep(name, wrong=wrong); print("     saw:", str(wrong[:2])[:1500])
here.close(APP); STATE.unlink(missing_ok=True); here.app_up(APP, "form", STATE); end = time.time() + 15
while not STATE.exists() or "button" not in c.look(APP)[1]:
    if time.time() > end: sys.exit("the fixture didn't open")
    time.sleep(.05)
wrong, times = [], []
for i in range(30):
    o = PLANS[i % 5]; ok, out, ms = c.act(APP, ("choose", "Plan", o)); times.append(ms)
    if not ok or f'"Plan" = "{o}"' not in c.look(APP)[1]: wrong.append((o, out))
check("one at a time, in an app", wrong, 30, times); wrong = []
for i in range(10):
    of = [PLANS[(i + j) % 5] for j in range(3)]; ok, out, _ = c.act(APP, *[("choose", "Plan", o) for o in of])
    if not ok or f'"Plan" = "{of[-1]}"' not in c.look(APP)[1]: wrong.append((of, out))
check("three in one plan", wrong, 10)
ok, out, _ = c.act(APP, ("choose", "Plan", "Team"), ("choose", "Plan", "Enterprise"), ("type", "Full name", "A"), ("type", "Email", "a@b.c"), ("click", "Continue")); time.sleep(.3)
got = json.loads(STATE.read_text("utf-8")); check("the app was told of the last one", [] if ok and got.get("plan") == "Enterprise" else [(got, out)], 1); here.close(APP)
w = Web(); a = str(w.pid); wrong, times = [], []
try:
    # The first look can come before the page is there, and says so. The next ones have it.
    looks, end = [], time.time() + 10
    while not looks or '"Category"' not in looks[-1] and "The page is still loading" in looks[-1] and time.time() < end: looks.append(c.look(a)[1])
    check(f"the page is there after {len(looks)} looks", [] if '"Category"' in looks[-1] else [looks[-1]], 1)
    for i in range(30):
        o = KINDS[i % 3]; ok, out, ms = c.act(a, ("choose", "Category", o)); times.append(ms); shown = f'"Category" = "{o}"' in c.look(a)[1]; end = time.time() + 2
        while w.state["category"] != o and time.time() < end: time.sleep(.01)
        if not ok or not shown or w.state["category"] != o: wrong.append((o, w.state["category"], out))
    check("one at a time, in a page", wrong, 30, times)
finally: w.close(); mcp.stop(); mcp.not_confirmed()
print(f"{len(bad)} failed"); sys.exit(bool(bad))
