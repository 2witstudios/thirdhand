"""Does raw input still show a button that a low-level hook has swallowed, and what does GetAsyncKeyState say?"""
import ctypes, threading, time
from ctypes import wintypes as t
u, k = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"); L = ctypes.c_ssize_t
class HOOK(ctypes.Structure): _fields_ = [("pt", t.POINT), ("data", t.DWORD), ("flags", t.DWORD), ("time", t.DWORD), ("extra", ctypes.c_size_t)]
class RID(ctypes.Structure): _fields_ = [("page", t.USHORT), ("usage", t.USHORT), ("flags", t.DWORD), ("hwnd", t.HWND)]
class HEAD(ctypes.Structure): _fields_ = [("type", t.DWORD), ("size", t.DWORD), ("dev", t.HANDLE), ("w", t.WPARAM)]
class MOUSE(ctypes.Structure): _fields_ = [("flags", t.USHORT), ("pad", t.USHORT), ("buttons", t.USHORT), ("bdata", t.USHORT), ("raw", t.ULONG), ("x", t.LONG), ("y", t.LONG), ("extra", t.ULONG)]
class RAW(ctypes.Structure): _fields_ = [("h", HEAD), ("m", MOUSE)]
PROC = ctypes.WINFUNCTYPE(L, t.HWND, t.UINT, t.WPARAM, t.LPARAM); HP = ctypes.WINFUNCTYPE(L, ctypes.c_int, t.WPARAM, t.LPARAM)
class WC(ctypes.Structure): _fields_ = [("style", t.UINT), ("proc", PROC), ("a", ctypes.c_int), ("b", ctypes.c_int), ("inst", t.HINSTANCE), ("icon", t.HANDLE), ("cur", t.HANDLE), ("br", t.HANDLE), ("menu", t.LPCWSTR), ("name", t.LPCWSTR)]
u.DefWindowProcW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM]; u.DefWindowProcW.restype = L
u.CallNextHookEx.argtypes = [t.HANDLE, ctypes.c_int, t.WPARAM, t.LPARAM]; u.CallNextHookEx.restype = L
u.CreateWindowExW.restype = t.HWND; u.CreateWindowExW.argtypes = [t.DWORD, t.LPCWSTR, t.LPCWSTR, t.DWORD] + [ctypes.c_int] * 4 + [t.HWND, t.HANDLE, t.HINSTANCE, t.LPVOID]
u.GetRawInputData.argtypes = [t.LPARAM, t.UINT, t.LPVOID, ctypes.POINTER(t.UINT), t.UINT]; u.SetWindowsHookExW.restype = t.HANDLE; u.SetWindowsHookExW.argtypes = [ctypes.c_int, HP, t.HINSTANCE, t.DWORD]
raw, hooked, swallow, ready = [], [], set(), threading.Event()
@PROC
def proc(h, m, w, l):
    if m == 0xFF:
        r, n = RAW(), t.UINT(ctypes.sizeof(RAW)); u.GetRawInputData(l, 0x10000003, ctypes.byref(r), ctypes.byref(n), ctypes.sizeof(HEAD))
        if r.h.type == 0 and r.m.buttons: raw.append((r.m.buttons, r.m.extra))
    return u.DefWindowProcW(h, m, w, l)
@HP
def hook(c, w, l):
    e = ctypes.cast(l, ctypes.POINTER(HOOK)).contents
    if c >= 0 and w != 0x200:
        hooked.append((hex(w), e.extra))
        if (w, e.extra) in swallow: return 1
    return u.CallNextHookEx(None, c, w, l)
def run():
    wc = WC(proc=proc, name="raw"); u.RegisterClassW(ctypes.byref(wc)); h = u.CreateWindowExW(0, "raw", "", 0, 0, 0, 0, 0, t.HWND(-3), None, None, None)
    u.RegisterRawInputDevices(ctypes.byref(RID(1, 2, 0x100, h)), 1, ctypes.sizeof(RID)); hk.append(u.SetWindowsHookExW(14, hook, None, 0)); ready.set(); m = t.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
hk = []; threading.Thread(target=run, daemon=True).start(); ready.wait(); print("hook", bool(hk[0]))
down = lambda: bool(u.GetAsyncKeyState(1) & 0x8000)
u.SetCursorPos(500, 400)
def case(name, sw, does):
    swallow.clear(); swallow.update(sw); raw.clear(); hooked.clear(); states = []
    for flag, mark in does: u.mouse_event(flag, 0, 0, 0, mark); time.sleep(.15); states.append(down())
    print(name, "| hook saw", hooked, "| raw saw", raw, "| down after each", states, flush=True)
    swallow.clear(); u.mouse_event(4, 0, 0, 0, 9); time.sleep(.2)
for n in range(2):
    case("nothing swallowed", [], [(2, 7), (4, 7)])
    case("press swallowed", [(0x201, 7)], [(2, 7), (4, 7)])
    case("release swallowed", [(0x202, 7)], [(2, 7), (4, 7)])
    case("press swallowed, ours sent, release swallowed", [(0x201, 7), (0x202, 7)], [(2, 7), (2, 5), (4, 7)])
    case("then ours released", [(0x201, 7), (0x202, 7)], [(2, 7), (2, 5), (4, 7), (4, 5)])
