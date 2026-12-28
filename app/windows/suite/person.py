"""The person's window: covers the others and writes down each key and click it gets, and of a button or the wheel
which it was, the keys held with it, and the mark its sender gave it. A plain window, which sees each message as Windows
sends it: a toolkit may put clicks together itself."""
import ctypes, json, time
from ctypes import wintypes as t
u, k = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"); u.SetProcessDPIAware()
LR = ctypes.c_ssize_t; PROC = ctypes.WINFUNCTYPE(LR, t.HWND, t.UINT, t.WPARAM, t.LPARAM)
u.DefWindowProcW.restype = LR; u.DefWindowProcW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM]; k.GetModuleHandleW.restype = t.HMODULE; k.GetModuleHandleW.argtypes = [t.LPCWSTR]
u.CreateWindowExW.restype = t.HWND; u.CreateWindowExW.argtypes = [t.DWORD, t.LPCWSTR, t.LPCWSTR, t.DWORD] + [ctypes.c_int] * 4 + [t.HWND, t.HMENU, t.HINSTANCE, t.LPVOID]
u.GetMessageExtraInfo.restype = ctypes.c_size_t; u.GetMessagePos.restype = t.DWORD
# 0x203 and 0x206: the second press of a double click.
MOUSE = {0x201: ("down", 1), 0x202: ("up", 1), 0x203: ("down", 1), 0x204: ("down", 3), 0x205: ("up", 3), 0x206: ("down", 3), 0x20A: ("wheel", 0)}
def say(what, value=""): print(json.dumps({"at": time.time(), "what": what, "value": value}), flush=True)
down = set()
@PROC
def proc(h, m, w, l):
    if m == 0x100: say("key", w)
    if m in MOUSE:
        (what, button), at, mark = MOUSE[m], u.GetMessagePos(), u.GetMessageExtraInfo(); x, y = (ctypes.c_short(n & 0xFFFF).value for n in (at, at >> 16))
        held = [name for key, name in ((0x10, "Shift"), (0x11, "Control"), (0x12, "Alt")) if u.GetKeyState(key) & 0x8000]
        # As a button or a text field does: the mouse is theirs from the first press to the last release.
        if what == "down": down.add(button); u.SetCapture(t.HWND(h))
        elif what == "up":
            down.discard(button)
            if not down: u.ReleaseCapture()
        if m in (0x201, 0x203): say("click", [x, y])
        say("mouse", [what, button, held, mark, x, y])
        if m in (0x203, 0x206): say("mouse", ["double", button, held, mark, x, y])
    if m == 0x112 and w & 0xFFF0 == 0xF100: return 0  # Alt alone would open the window's own menu
    return u.DefWindowProcW(h, m, w, l)
class WC(ctypes.Structure): _fields_ = [("style", t.UINT), ("proc", PROC), ("a", ctypes.c_int), ("b", ctypes.c_int), ("inst", t.HINSTANCE), ("icon", t.HICON), ("cur", t.HANDLE), ("bg", t.HBRUSH), ("menu", t.LPCWSTR), ("name", t.LPCWSTR)]
me = k.GetModuleHandleW(None); u.RegisterClassW(ctypes.byref(WC(8, proc, 0, 0, me, None, None, 6, None, "PlainPerson")))
h = u.CreateWindowExW(0, "PlainPerson", "The person's", 0x10CF0000, 0, 0, 1000, 700, None, None, me, None); u.SetForegroundWindow(t.HWND(h)); say("window", h); m = t.MSG()
while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.TranslateMessage(ctypes.byref(m)); u.DispatchMessageW(ctypes.byref(m))
