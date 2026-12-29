"""Measuring, never merged: how often HandSettings comes to the front, and what brings it up. usage: settings_front.py MINUTES
Each round starts it anew, as `test.py` does, then either acts on it as there ("act"), only looks at it ("look"), or leaves it alone ("none")."""
import collections, ctypes, json, os, sys, threading, time
os.environ["THIRDHAND_TRACE"] = "1"
import here
from here import OUT, TRACE
from mcp import start, stop
if "CI" not in os.environ: sys.exit("this opens windows. Run it in CI")
u, moves, going = ctypes.WinDLL("user32"), [], True
u.GetForegroundWindow.restype = ctypes.c_void_p
def watch():
    was = None
    while going:
        h = u.GetForegroundWindow(); p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p))
        if p.value != was: was = p.value; moves.append((time.time(), was))
        time.sleep(.001)
threading.Thread(target=watch, daemon=True).start()
c = start(full=True); NAME, end = "HandSettings", time.time() + 60 * float(sys.argv[1]); rounds, up, shown = collections.Counter(), collections.Counter(), 0
STEPS = (("click", "Dark"), ("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup"))
n = 0
try:
    while time.time() < end:
        how = ("act", "act", "look", "none")[n % 4]; n += 1
        f = OUT / f"test-{NAME}.json"; here.close(NAME); f.unlink(missing_ok=True); first, at = len(moves), time.time(); here.app_up(NAME, f); pid = here.ours[NAME].pid; began = ended = None
        while not f.exists(): time.sleep(.02)
        if how != "none":
            while "button" not in c.look(NAME)[1]: time.sleep(.05)
        if how == "act": began = time.time(); ok, out, _ = c.act(NAME, *STEPS); ended = time.time(); rounds["act that failed"] += not ok
        time.sleep(1); rounds[how] += 1; ms = lambda x: x and round((x - at) * 1000, 1); mine = moves[first:]
        came = [(ms(t), ms(mine[i + 1][0]) if i + 1 < len(mine) else "stays", "in the act" if began and began <= t <= ended else "after the act" if ended and t > ended else "before any act") for i, (t, p) in enumerate(mine) if p == pid]
        if came:
            for when in {w for _, _, w in came}: up[how, when] += 1
            if shown < 12:
                shown += 1; print(f"CAME round {n}, {how}: started at 0, act from {ms(began)} to {ms(ended)} ms; in front (from, to, when): {came}; every change: {[(ms(t), p if p != pid else NAME) for t, p in mine]}", flush=True)
                for l in TRACE.read_text("utf8", errors="replace").splitlines():
                    if l[:9].isdigit() and at <= (t := float(l.split(" ", 1)[0])) <= at + 8: print(f"     {ms(t)} ms: {l.split(' ', 1)[1]}", flush=True)
finally: going = False; here.close(NAME); stop()
print(f"ROUNDS {dict(rounds)}; CAME {({f'{h}, {w}': k for (h, w), k in up.items()})}")
