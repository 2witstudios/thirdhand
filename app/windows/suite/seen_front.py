"""test.py as it is, and beside it: what was in front, looked at every ms, what Windows told of it, and thirdhand's own trace. Printed for each call to HandSettings, so that
a run in which it came in front can be laid beside one in which it didn't."""
import collections, ctypes, os, pathlib, runpy, subprocess, sys, threading, time
from ctypes import wintypes as t
import here, mcp
u, k = ctypes.WinDLL("user32"), ctypes.windll.kernel32; H = ctypes.c_void_p; u.GetForegroundWindow.restype = H; u.SetWinEventHook.restype = H
trace, fronts, polled, calls = [], [], [], []
class Last(ctypes.Structure): _fields_ = [("size", t.UINT), ("at", t.DWORD)]
def idle(): i = Last(8, 0); u.GetLastInputInfo(ctypes.byref(i)); return (k.GetTickCount() - i.at) & 0xFFFFFFFF
def serve(exe, *args):
    p = subprocess.Popen([exe, "serve", *args], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env={**os.environ, "THIRDHAND_TRACE": "1"})
    threading.Thread(target=lambda: [trace.append((time.time(), l.decode("utf-8", "replace").strip())) for l in p.stderr], daemon=True).start()
mcp.serve = serve
def what(h):
    b, c, p = ctypes.create_unicode_buffer(60), ctypes.create_unicode_buffer(60), t.DWORD(); u.GetWindowTextW(H(h), b, 60); u.GetClassNameW(H(h), c, 60); u.GetWindowThreadProcessId(H(h), ctypes.byref(p)); return f"{b.value!r} ({c.value}) of {p.value}" if h else "nothing"
HOOK = ctypes.WINFUNCTYPE(None, H, t.DWORD, H, t.LONG, t.LONG, t.DWORD, t.DWORD)
@HOOK
def told(hook, event, h, o, c, thread, at): fronts.append((time.time(), what(h or 0)))
def listen():
    u.SetWinEventHook(3, 3, None, told, 0, 0, 0); m = t.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
def poll():
    was = -1
    while True:
        h = u.GetForegroundWindow() or 0
        if h != was: polled.append((time.time(), what(h))); was = h
        time.sleep(.001)
for f in (listen, poll): threading.Thread(target=f, daemon=True).start()
doing = here.doing
def also(words):
    doing(words)
    if "HandSettings" in str(words) and "act" in str(words): calls.append((time.time(), idle(), str(words)))
here.doing = also
if getattr(mcp, "doing", None) is doing: mcp.doing = also
code = 0
try: runpy.run_path(str(pathlib.Path(__file__).with_name("test.py")), run_name="__main__")
except SystemExit as e: code = e.code or 0
for i, (at, ms, words) in enumerate(calls):
    if not words.startswith("this call began"): continue
    at_ = lambda x: round((x - at) * 1000, 1); before = [w for a, w in polled if a < at][-1:]
    span = lambda all, lo=-.7, hi=.7: [(at_(a), w) for a, w in all if at + lo < a < at + hi]
    up = any("'HandSettings'" in w for _, w in span(polled, -.05))
    print(f"CALL {'DARK' if 'Dark' in words else 'SOUNDS'} {'CAME' if up else 'stayed'}: last input {ms} ms before, in front before {before}\n  LOOKED {span(polled)}\n  TOLD {span(fronts)}\n  TRACE {span(trace, -.7, .1)}", flush=True)
sys.exit(code)
