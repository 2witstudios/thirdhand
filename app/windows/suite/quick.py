"""Choices in quick succession, each checked by a separate look: an app can show a choice and still lose it."""
import os; os.environ["THIRDHAND_TRACE"] = "1"
import json, threading, os, pathlib, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import here
from here import APP, OUT
import mcp
from mcp import start
from web import Web
STATE = OUT / "quick-state.json"; PLANS = ["Free", "Enterprise", "Team yearly", "Free", "Team"]; KINDS = ["Developer Tools", "Utilities", "Games"]; c = start(full=True); bad = []
def check(name, wrong, runs, ms=()):
    print("FAIL" if wrong else "ok  ", f"{name}: {runs - len(wrong)} of {runs} right" + (f" (median {sorted(ms)[len(ms) // 2]} ms)" if ms else ""), flush=True)
    if wrong: bad.append(name); here.keep(name, wrong=wrong); print("     saw:", str(wrong[:2])[:1500])
from drawing import listen, WINDOWS
def traced(): return here.TRACE.read_text("utf8", errors="replace").splitlines() if here.TRACE.exists() else []
off = time.time() - time.perf_counter(); w = Web(); a = str(w.pid); threading.Thread(target=listen, args=(w.pid,), daemon=True).start(); wrong, times, n, slow = [], [], 0, 0
try:
    end = time.time() + 10
    while '"Category"' not in c.look(a)[1] and time.time() < end: pass
    print("the page's part begins", flush=True); print("\n".join(l[:260] for l in traced() if "SIGHT" in l)); ends = time.time() + 240
    while time.time() < ends:
        at, began = len(traced()), time.time(); o = KINDS[n % 3]; n += 1; ok, out, ms = c.act(a, ("choose", "Category", o)); times.append(ms); between = time.time(); shown = f'"Category" = "{o}"' in c.look(a)[1]; ended = time.time(); end = ended + 2
        while w.state["category"] != o and time.time() < end: time.sleep(.01)
        fine = ok and shown and w.state["category"] == o; slow += ended - began > 1.5
        if fine and ended - began <= 1.5: continue
        if not fine: wrong.append((o, w.state["category"], out))
        if len(wrong) + slow > 12: continue
        print(f"{'WRONG' if not fine else 'SLOW'} {n}: {o}, the step {ms} ms, the look {(ended - between) * 1000:.0f} ms, began {began:.3f}; {out[:130]!r}", flush=True)
        for l in traced()[at:]: print("     " + l[:330])
        print("     windows that pages are drawn in:", [(e, f"{h:x}", round(off + when, 3)) for e, h, when in WINDOWS if began - .5 < off + when < ended], flush=True)
    check("one at a time, in a page", wrong, n, times); print(f"slow: {slow} of {n}"); s = [l.split("SIGHT", 1)[1].strip() for l in traced() if "SIGHT" in l]
    import collections, re
    for k, v in collections.Counter(re.sub(r"[0-9a-f]{3,}|\d+", "#", l)[:150] for l in s).most_common(25): print(f"   {v} x {k}")
finally: w.close(); mcp.stop()
print(f"{len(bad)} failed"); sys.exit(bool(bad))
