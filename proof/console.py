"""Does a click in the machine's console stop the job? Prints for 40 s after it."""
import ctypes, sys, time
sys.path[:0] = ["bench", "proof/apps"]
import here
from check import HOSTED
u = ctypes.windll.user32; mine = {p: n for n in HOSTED for p in here.pids(n)}; found = []
class R(ctypes.Structure): _fields_ = [(k, ctypes.c_long) for k in "ltrb"]
@ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
def each(h, _):
    h = ctypes.c_void_p(h); p = ctypes.c_ulong(); u.GetWindowThreadProcessId(h, ctypes.byref(p)); b = ctypes.create_unicode_buffer(80); u.GetClassNameW(h, b, 80); r = R(); u.GetWindowRect(h, ctypes.byref(r))
    if u.IsWindowVisible(h) and r.r > r.l:
        print(p.value, mine.get(p.value, "?"), b.value, (r.l, r.t, r.r, r.b), "minimised" if u.IsIconic(h) else "", flush=True)
        if p.value in mine and not u.IsIconic(h): found.append((h, r))
    return True
u.EnumWindows(each, None); here.OUT.mkdir(exist_ok=True); here.picture(here.OUT / "desk.png")
if sys.argv[1] == "click" and found:
    h, r = found[0]; u.ShowWindow(h, 9); u.SetForegroundWindow(h); time.sleep(.5); u.SetCursorPos((r.l + r.r) // 2, (r.t + r.b) // 2); u.mouse_event(2, 0, 0, 0, 0); time.sleep(.05); u.mouse_event(4, 0, 0, 0, 0); print("clicked", flush=True)
if sys.argv[1] == "copy" and found:
    h, r = found[0]; u.ShowWindow(h, 9); u.SetForegroundWindow(h); time.sleep(.5); print("in front:", here.front_app(), flush=True)
    for k, up in ((0x11, 0), (0x43, 0), (0x43, 2), (0x11, 2)): u.keybd_event(k, 0, up, 0)
    print("Ctrl+C", flush=True)
for i in range(40): time.sleep(1); print(i, flush=True)

