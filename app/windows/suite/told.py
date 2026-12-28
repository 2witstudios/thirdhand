"""Whether Windows tells a program without a window in sight of every lock, unlock and screen saver. It listens in three ways at once, and beside that looks at the
state itself every 5 ms, which is what each message is counted against. Only for hosted machines."""
import collections, ctypes, statistics, threading, time
from ctypes import wintypes as t
import session
u, k, wts = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"), ctypes.WinDLL("wtsapi32"); H = ctypes.c_void_p
LR = ctypes.c_ssize_t; PROC = ctypes.WINFUNCTYPE(LR, H, t.UINT, t.WPARAM, t.LPARAM); HOOK = ctypes.WINFUNCTYPE(None, H, t.DWORD, H, t.LONG, t.LONG, t.DWORD, t.DWORD)
u.DefWindowProcW.restype = LR; u.DefWindowProcW.argtypes = [H, t.UINT, t.WPARAM, t.LPARAM]; u.CreateWindowExW.restype = u.SetWinEventHook.restype = k.GetModuleHandleW.restype = H
class WC(ctypes.Structure): _fields_ = [("style", t.UINT), ("proc", PROC), ("a", ctypes.c_int), ("b", ctypes.c_int), ("inst", H), ("icon", H), ("cur", H), ("bg", H), ("menu", t.LPCWSTR), ("name", t.LPCWSTR)]
heard, truth, on = [], [], [True]  # (when, by which way, what); (when, what)
def saver(): b = ctypes.c_int(); u.SystemParametersInfoW(0x72, 0, ctypes.byref(b), 0); return bool(b.value)
ways = {}
@PROC
def proc(h, m, w, l):
    if m == 0x2B1: heard.append((time.time(), ways.get(h, "?"), {7: "locked", 8: "unlocked"}.get(w, f"session {w}")))
    return u.DefWindowProcW(h, m, w, l)
@HOOK
def switched(hook, event, h, o, c, thread, at): heard.append((time.time(), "desktop switch", f"to {session.desktop()}"))
def _listen():
    me = k.GetModuleHandleW(None); u.RegisterClassW(ctypes.byref(WC(0, proc, 0, 0, me, None, None, None, None, "ToldTrial"))); said = {}
    for way, parent in (("a window never shown", None), ("a window for messages only", H(-3 & 0xFFFFFFFFFFFFFFFF))):
        h = u.CreateWindowExW(0, "ToldTrial", None, 0x80000000, 0, 0, 0, 0, parent, None, H(me), None); ways[h] = way; said[way] = (bool(h), wts.WTSRegisterSessionNotification(H(h), 0))
    said["desktop switch"] = bool(u.SetWinEventHook(0x20, 0x20, None, switched, 0, 0, 0)); print("LISTENS", said, flush=True); m = t.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
def _look():
    was = (False, False)
    while on[0]:
        now = (session.flags() == 0, saver())
        if now[0] != was[0]: truth.append((time.time(), "locked" if now[0] else "unlocked"))
        if now[1] != was[1]: truth.append((time.time(), "saver on" if now[1] else "saver off"))
        was = now; time.sleep(.005)
def start(): [threading.Thread(target=f, daemon=True).start() for f in (_listen, _look)]
def tell():
    """For each change that was, which way told of it, and how long after the change was seen. Less than nothing: the message was first."""
    on[0] = False; time.sleep(.3)
    for what in ("locked", "unlocked", "saver on", "saver off"):
        at = [a for a, w in truth if w == what]
        for way in ("a window never shown", "a window for messages only") if "locked" in what else ("desktop switch",):
            late = []
            for a in at: near = [b - a for b, w, x in heard if w == way and (x == what or way == "desktop switch") and -1 < b - a < 3]; late.append(min(near, key=abs) if near else None)
            got = [round(1000 * x) for x in late if x is not None]; print(f"TOLD of {what} by {way}: {len(got)} of {len(at)}" + (f"; ms after it was seen: median {statistics.median(got):.0f}, from {min(got)} to {max(got)}" if got else ""), flush=True)
    for a, b in (("locked", "unlocked"), ("saver on", "saver off")):
        begins = [x for x, w in truth if w == a]; spans = [round(next((y for y, w in truth if w == b and y > x), x) - x, 2) for x in begins]; print(f"SPANS {a} to {b}, s: {spans}", flush=True)
    print("ALL MESSAGES", collections.Counter((w, x) for _, w, x in heard), flush=True)
