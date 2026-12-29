"""Does HandSettings come in front as a step is done in it, more often with one build than with the other? The row of test.py by itself, each round with the app started
anew and with the two builds in turns, on one machine. What was in front is written down as Windows tells it, with every line of thirdhand's own trace around it.

  hs_front.py ROUNDS     of each build
"""
import collections, ctypes, json, os, pathlib, subprocess, sys, threading, time
from ctypes import wintypes as t
import here, mcp
from here import OUT
BUILDS = {"main": here.BUILT, "before": here.HERE / "build-before"}; ROUNDS = int(sys.argv[1]); u, k = ctypes.WinDLL("user32"), ctypes.windll.kernel32; H = ctypes.c_void_p
trace, fronts, polled = collections.deque(maxlen=4000), collections.deque(maxlen=400), collections.deque(maxlen=400)
def serve(exe, *args):
    p = subprocess.Popen([exe, "serve", *args], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env={**os.environ, "THIRDHAND_TRACE": "1"})
    def read():
        for l in p.stderr: trace.append((time.time(), l.decode("utf-8", "replace").strip()))
    threading.Thread(target=read, daemon=True).start()
mcp.serve = serve
def what(h):
    b, c, p = ctypes.create_unicode_buffer(80), ctypes.create_unicode_buffer(80), t.DWORD(); u.GetWindowTextW(H(h), b, 80); u.GetClassNameW(H(h), c, 80); u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return p.value, f"{b.value!r} ({c.value}) of process {p.value}"
HOOK = ctypes.WINFUNCTYPE(None, H, t.DWORD, H, t.LONG, t.LONG, t.DWORD, t.DWORD)
@HOOK
def told(hook, event, h, o, c, thread, at): fronts.append((time.time(), (k.GetTickCount() - at) & 0xFFFFFFFF, *what(h or 0), thread))
def listen():
    u.SetWinEventHook.restype = H; print("LISTENS", bool(u.SetWinEventHook(3, 3, None, told, 0, 0, 0)), flush=True); m = t.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
def poll():
    u.GetForegroundWindow.restype = H; was = -1
    while True:
        h = u.GetForegroundWindow() or 0
        if h != was: polled.append((time.time(), *what(h))); was = h
        time.sleep(.001)
for f in (listen, poll): threading.Thread(target=f, daemon=True).start()
time.sleep(.3); score = {b: collections.Counter() for b in BUILDS}
def hard(c):
    f = OUT / "test-HandSettings.json"; here.close("HandSettings"); f.unlink(missing_ok=True); here.app_up("HandSettings", f); end = time.time() + 20
    while (not f.exists() or "button" not in c.look("HandSettings")[1]) and time.time() < end: time.sleep(.05)
    return here.ours["HandSettings"].pid
CALLS = [("Sounds first", (("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup"), ("type", "Backups to keep", "7"), ("click", "Apply"))), ("Dark first", (("click", "Dark"), ("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup")))]
last = t.DWORD(); u.SystemParametersInfoW(0x2000, 0, ctypes.byref(last), 0); print("Windows' own time before an app may come forward by itself, ms:", last.value, flush=True)
for n in range(ROUNDS):
    for build in (("main", "before") if n % 2 == 0 else ("before", "main")):
        mcp.BIN, mcp.FULL = BUILDS[build] / "thirdhand.exe", BUILDS[build] / "at-full.exe"; c = mcp.start(full=True)
        for call, steps in CALLS:
            pid = hard(c); began = time.time(); ok, out, ms = c.act("HandSettings", *steps); ended = time.time(); time.sleep(.3)
            at = lambda x: round((x - began) * 1000, 1); up = [(at(a), w) for a, p, w in polled if p == pid and a >= began - .05]; heard = [(at(a), late, w, th) for a, late, p, w, th in fronts if a >= began - .5]
            score[build][call, "CAME IN FRONT" if up or any(at_ > -50 and f"process {pid}" in w for at_, _, w, _ in heard) else "stayed behind", "" if ok else "the step FAILED"] += 1
            if up or not ok or any(f"process {pid}" in w for _, _, w, _ in heard):
                lines = [(at(a), l) for a, l in trace if began - .5 < a < ended + .3]
                print(f"CAME {build} round {n}, {call}: ok {ok}, {ms} ms, idle {here.idle():.0f} s\n  in front, looked at every ms: {[(at(a), w) for a, p, w in polled if a >= began - .5]}\n  told by Windows (heard at, late by, what, thread): {heard}\n  thirdhand's trace: {lines[:60]}" + ("" if ok else f"\n  {out[:300]}"), flush=True)
        c.close(); here.close("HandSettings")
    if n % 10 == 9: print(f"after {n + 1} rounds: " + "; ".join(f"{b} {dict(s)}" for b, s in score.items()), flush=True)
mcp.stop(); print("TOTAL " + "; ".join(f"{b}, {ROUNDS} rounds: {dict(s)}" for b, s in score.items()), flush=True)
