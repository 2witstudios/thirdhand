"""What Windows puts in front for each of its own surfaces: class, program, styles."""
import ctypes, os, subprocess, time
from ctypes import wintypes as t
u, k, dwm = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"), ctypes.WinDLL("dwmapi")
u.GetForegroundWindow.restype = t.HWND; k.OpenProcess.restype = t.HANDLE; u.GetWindowLongW.restype = t.DWORD; u.FindWindowW.restype = t.HWND
def front():
    h = t.HWND(u.GetForegroundWindow()); p = t.DWORD(); c = ctypes.create_unicode_buffer(100); n = ctypes.create_unicode_buffer(500); s = t.DWORD(500)
    u.GetWindowThreadProcessId(h, ctypes.byref(p)); u.GetClassNameW(h, c, 100); q = t.HANDLE(k.OpenProcess(0x1000, False, p.value)); k.QueryFullProcessImageNameW(q, 0, n, ctypes.byref(s)); k.CloseHandle(q)
    st, ex = u.GetWindowLongW(h, -16), u.GetWindowLongW(h, -20)
    return (c.value, n.value, "caption" if st & 0xC00000 == 0xC00000 else "none", hex(st), hex(ex))
def keys(*ks):
    for x in ks: u.keybd_event(x, 0, 0, 0)
    for x in reversed(ks): u.keybd_event(x, 0, 2, 0)
def click(x, y): u.SetCursorPos(x, y); time.sleep(.05); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
W, ALT, TAB = 0x5B, 0x12, 9
bar = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW("Shell_TrayWnd", None)), ctypes.byref(bar)); mid = (bar.top + bar.bottom) // 2; wide = bar.right
app = subprocess.Popen(["mspaint.exe"] if os.path.exists(r"C:\Windows\System32\mspaint.exe") else ["charmap.exe"]); time.sleep(4); print("app", front(), "bar", (bar.left, bar.top, bar.right, bar.bottom))
def see(name, does, *after):
    does(); seen = []; end = time.time() + 2.5
    while time.time() < end:
        f = front()
        if not seen or seen[-1] != f: seen.append(f)
        time.sleep(.01)
    print("==", name); [print("   ", f) for f in seen]
    for a in after: a()
    keys(0x1B); time.sleep(.4); keys(0x1B); time.sleep(.8); print("    then", front()[0], flush=True)
see("Start", lambda: keys(W))
see("Start, typed", lambda: (keys(W), time.sleep(1), keys(0x43), keys(0x41)))
see("Search Win+S", lambda: keys(W, 0x53))
see("taskbar, empty place", lambda: click(int(wide * .72), mid))
see("taskbar by Win+T", lambda: keys(W, 0x54))
see("Win+X", lambda: keys(W, 0x58))
see("taskbar, right click", lambda: (u.SetCursorPos(int(wide * .72), mid), u.mouse_event(8, 0, 0, 0, 0), u.mouse_event(16, 0, 0, 0, 0)))
see("notifications Win+N", lambda: keys(W, 0x4E))
see("quick settings Win+A", lambda: keys(W, 0x41))
see("emoji Win+.", lambda: keys(W, 0xBE))
see("clipboard Win+V", lambda: keys(W, 0x56))
see("Snap Win+Z", lambda: keys(W, 0x5A))
see("Snap left, then its choice", lambda: keys(W, 0x25))
see("hidden icons Win+B", lambda: (keys(W, 0x42), time.sleep(.5), keys(0x0D)))
see("Win+Tab", lambda: keys(W, TAB))
see("Run Win+R", lambda: keys(W, 0x52))
see("folder Win+E", lambda: keys(W, 0x45))
see("Project Win+P", lambda: keys(W, 0x50))
see("Win+K cast", lambda: keys(W, 0x4B))
see("Alt+Tab", lambda: (u.keybd_event(ALT, 0, 0, 0), keys(TAB)), lambda: u.keybd_event(ALT, 0, 2, 0))
