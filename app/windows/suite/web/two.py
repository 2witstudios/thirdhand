"""Measuring: what the questions of the window for files name if two windows of the browser are open."""
import ctypes, pathlib, subprocess, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import here, clicks, files; from clicks import t, u
from mcp import start, stop; from web import Web
bad = []; edge = "edge" in sys.argv
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or bad.append(name)
def called(h): text = ctypes.create_unicode_buffer(200); u.GetWindowTextW(t.HWND(h), text, 200); return text.value
c = start(full=True); w = Web(**({"browser": "Microsoft/Edge/Application/msedge.exe"} if edge else {})); a = str(w.pid)
try:
    beside = clicks.Beside(w, w.url + "mine"); before = beside.windows(); subprocess.run([here.ours[w.profile].args[0], f"--user-data-dir={w.profile}", "--new-window", w.url + "mine"], timeout=20); end = time.time() + 10
    while not (new := [h for h in beside.windows() if h not in before]) and time.time() < end: time.sleep(.05)
    second, first = new[0], before[0]; time.sleep(1.5); print("the windows:", [called(h) for h in (first, second)], flush=True)
    def windows(step):
        """Both have to be there as it is asked, in this order: from the top."""
        both = [called(h) for h in beside.windows()]; print(f"open   {step}: {both}", flush=True); there = {first, second} <= set(beside.windows()); there or check("both windows of the browser are open", False, both)
    files.WINDOWS = windows
    for place in ("over", "under"):
        top, low = (second, first) if place == "over" else (first, second); u.SetWindowPos(t.HWND(top), None, 0, 0, 0, 0, 0x13); u.SetWindowPos(t.HWND(low), t.HWND(top), 0, 0, 0, 0, 0x13); time.sleep(.3)
        print(f"== the other window lies {place} the one that the file is for", flush=True); files.asked(start, w, a, check)
finally: w.close(); stop()
print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
