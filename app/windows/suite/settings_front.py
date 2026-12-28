"""When does HandSettings come in front of the person in test.py, and by whose doing? The same two parts of it, again and again, with every move of the front
written down beside what was done just then."""
import ctypes, json, sys, threading, time
import here
from here import OUT
from mcp import start
ROUNDS = 30; u = ctypes.windll.user32; u.GetForegroundWindow.restype = ctypes.c_void_p; moves, doing, bad = [], ["start"], 0
def watch():
    last = None
    while True:
        h = u.GetForegroundWindow(); p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)); b = ctypes.create_unicode_buffer(80); u.GetWindowTextW(ctypes.c_void_p(h), b, 80); now = (p.value, b.value)
        if now != last: moves.append((time.perf_counter(), now, doing[0], round(here.idle(), 1))); last = now
        time.sleep(.001)
c = start(full=True); threading.Thread(target=watch, daemon=True).start()
def hard(app):
    f = OUT / f"test-{app}.json"; doing[0] = "closing the one before"; here.close(app); f.unlink(missing_ok=True); doing[0] = "starting it"; here.app_up(app, f)
    while not f.exists() or "button" not in c.look(app)[1]: time.sleep(.05)
PARTS = {"numbers": (("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup"), ("type", "Backups to keep", "7"), ("click", "Apply")), "tabs": (("click", "Dark"), ("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup"))}
for n in range(ROUNDS):
    for part, steps in PARTS.items():
        since = len(moves); began = time.perf_counter(); hard("HandSettings"); pid = here.ours["HandSettings"].pid; up = time.perf_counter(); doing[0] = part; ok, out, ms = c.act("HandSettings", *steps); doing[0] = "after " + part; time.sleep(.2)
        came = [(round((t - up) * 1000), who, what, idle) for t, who, what, idle in moves[since:]]; mine = any(who[0] == pid for _, who, _, _ in came); bad += mine
        if mine or n == 0 or not ok: print(f"{'CAME' if mine else 'ok  '} round {n} {part}: open after {(up - began) * 1000:.0f} ms, steps {ms} ms, ok {ok}; front (ms from the first step, who, during, idle s): {came}\n     {out[:900]}", flush=True)
print(f"COUNT HandSettings came in front in {bad} of {2 * ROUNDS}; the front in all: {[(m[1], m[2]) for m in moves][:12]}", flush=True); here.close("HandSettings"); sys.exit(bool(bad))
