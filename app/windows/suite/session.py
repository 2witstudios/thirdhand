"""What this Windows session says of itself: locked or not, the screen on or off, who is in front, and a picture of a window. Only looks,
but for `lock` and `screen_off`, which are for hosted machines."""
import ctypes, os, time, winreg
from ctypes import wintypes as t
if "CI" not in os.environ: raise SystemExit("this locks the computer. Run it in CI")
u, k, g = ctypes.WinDLL("user32", use_last_error=True), ctypes.windll.kernel32, ctypes.windll.gdi32
wts, power = ctypes.WinDLL("wtsapi32", use_last_error=True), ctypes.windll.powrprof
u.GetForegroundWindow.restype = u.FindWindowW.restype = u.OpenInputDesktop.restype = u.GetDC.restype = u.GetWindowDC.restype = ctypes.c_void_p
g.CreateCompatibleDC.restype = g.CreateCompatibleBitmap.restype = g.SelectObject.restype = ctypes.c_void_p
wts.WTSQuerySessionInformationW.argtypes = [ctypes.c_void_p, t.DWORD, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p]; wts.WTSFreeMemory.argtypes = [ctypes.c_void_p]

def flags():
    """WTSINFOEX's SessionFlags: 0 is locked, 1 is not, anything else isn't known."""
    p, n = ctypes.c_void_p(), t.DWORD()
    if not wts.WTSQuerySessionInformationW(None, 0xFFFFFFFF, 25, ctypes.byref(p), ctypes.byref(n)): return f"error {ctypes.get_last_error()}"
    raw = ctypes.string_at(p, n.value); wts.WTSFreeMemory(p)
    return int.from_bytes(raw[16:20], "little", signed=True)  # level, padding, session, state, flags
def desktop():
    """The desktop that takes the input. Another program's can't be opened, and that is told as the error."""
    d = u.OpenInputDesktop(0, False, 1)
    if not d: return f"error {ctypes.get_last_error()}"
    b, n = ctypes.create_unicode_buffer(64), t.DWORD(); u.GetUserObjectInformationW(ctypes.c_void_p(d), 2, b, 128, ctypes.byref(n)); u.CloseDesktop(ctypes.c_void_p(d)); return b.value
def front():
    h = u.GetForegroundWindow(); b = ctypes.create_unicode_buffer(120); h and u.GetWindowTextW(ctypes.c_void_p(h), b, 120); return b.value if h else "nobody"
class Last(ctypes.Structure): _fields_ = [("size", t.UINT), ("at", t.UINT)]
def idle(): l = Last(8, 0); u.GetLastInputInfo(ctypes.byref(l)); return ((k.GetTickCount() - l.at) & 0xFFFFFFFF) / 1000

SCREEN = {"now": "untold"}
class Guid(ctypes.Structure): _fields_ = [("a", t.DWORD), ("b", t.WORD), ("c", t.WORD), ("d", ctypes.c_ubyte * 8)]
@ctypes.WINFUNCTYPE(t.ULONG, ctypes.c_void_p, t.ULONG, ctypes.c_void_p)
def _told(_, kind, setting):
    if kind == 0x8013: SCREEN["now"] = {0: "off", 1: "on", 2: "dimmed"}.get(int.from_bytes(ctypes.string_at(setting, 21)[20:21], "little"), "?")
    return 0
class _Params(ctypes.Structure): _fields_ = [("call", ctypes.c_void_p), ("context", ctypes.c_void_p)]
_params, _held = _Params(ctypes.cast(_told, ctypes.c_void_p), None), ctypes.c_void_p()
_state = Guid(0x6FE69556, 0x704A, 0x47A0, (ctypes.c_ubyte * 8)(0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47))
TOLD = power.PowerSettingRegisterNotification(ctypes.byref(_state), 2, ctypes.byref(_params), ctypes.byref(_held))

def state(): return {"SessionFlags": flags(), "input desktop": desktop(), "screen": SCREEN["now"], "in front": front(), "idle": round(idle(), 1)}
def until(is_so, seconds):
    end = time.time() + seconds
    while not is_so() and time.time() < end: time.sleep(.1)
    return is_so()
def lock():
    ctypes.set_last_error(0); said = u.LockWorkStation(); why = ctypes.get_last_error(); began = time.time(); so = until(lambda: flags() == 0, 20)
    print(f"LOCK LockWorkStation said {said}, error {why}; locked by the session's own flag: {so}, after {time.time() - began:.1f} s; {state()}", flush=True); return so
def screen_off():
    n = ctypes.c_size_t(); u.SendMessageTimeoutW(ctypes.c_void_p(0xFFFF), 0x112, ctypes.c_size_t(0xF170), ctypes.c_ssize_t(2), 2, 2000, ctypes.byref(n)); so = until(lambda: SCREEN["now"] == "off", 10)
    print(f"SCREEN asked to go off; Windows says it is: {SCREEN['now']} (told of it: {TOLD == 0}); {state()}", flush=True); return so
def screen_on(): u.mouse_event(1, 1, 0, 0, 0); so = until(lambda: SCREEN["now"] == "on", 10); print(f"SCREEN back on: {so}; {state()}", flush=True)

def colours(window):
    """How many different colours a window's own picture has, and what the screen gives there. One colour is an empty picture."""
    r = t.RECT(); u.GetWindowRect(ctypes.c_void_p(window), ctypes.byref(r)); w, h = r.right - r.left, r.bottom - r.top; got = {}
    if w <= 0 or h <= 0: return "no size"
    for name in ("PrintWindow", "screen"):
        s = u.GetDC(None); d = g.CreateCompatibleDC(ctypes.c_void_p(s)); b = g.CreateCompatibleBitmap(ctypes.c_void_p(s), w, h); g.SelectObject(ctypes.c_void_p(d), ctypes.c_void_p(b))
        ok = u.PrintWindow(ctypes.c_void_p(window), ctypes.c_void_p(d), 2) if name == "PrintWindow" else g.BitBlt(ctypes.c_void_p(d), 0, 0, w, h, ctypes.c_void_p(s), r.left, r.top, 0x00CC0020)
        head = (ctypes.c_ubyte * 40)(); ctypes.memmove(head, b"".join(x.to_bytes(n, "little", signed=True) for x, n in ((40, 4), (w, 4), (-h, 4), (1, 2), (32, 2))) + bytes(24), 40)
        px = (ctypes.c_uint32 * (w * h))(); g.GetDIBits(ctypes.c_void_p(d), ctypes.c_void_p(b), 0, h, px, head, 0); got[name] = f"{'made' if ok else 'refused'}, {len({p & 0xFFFFFF for p in px})} colours"
        g.DeleteDC(ctypes.c_void_p(d)); g.DeleteObject(ctypes.c_void_p(b)); u.ReleaseDC(None, ctypes.c_void_p(s))
    return got
AUTO = ("AutoAdminLogon", "ForceAutoLogon", "AutoLogonCount", "DisableLockWorkstation")
def signs_in_by_itself(off=False):
    """Hosted machines sign in by themselves, which can end a lock at once. `off` ends that, so that a lock is one, as on a person's machine. No password is read."""
    said = {}
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", 0, winreg.KEY_ALL_ACCESS) as key:
        for name in AUTO:
            try: said[name] = winreg.QueryValueEx(key, name)[0]
            except FileNotFoundError: continue
            if off and name != "DisableLockWorkstation": winreg.SetValueEx(key, name, 0, winreg.REG_SZ, "0")
    return said
def holds(seconds):
    """Nobody does anything, thirdhand neither. How long does the lock hold?"""
    began = time.time(); held = not until(lambda: flags() != 0, seconds); print(f"HOLDS with nothing done: {held}, looked for {time.time() - began:.1f} s; {state()}", flush=True); return held
def touched(): u.mouse_event(1, 1, 0, 0, 0); u.mouse_event(1, -1, 0, 0, 0); time.sleep(.2)  # as a person at the mouse
