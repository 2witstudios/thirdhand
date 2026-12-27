"""Who may be given the right to come forward, with each kind of window in front, and does that take it from the app before?"""
import ctypes, os, subprocess, sys, time, collections
from ctypes import wintypes as W
u, k, nt = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("ntdll")
u.GetForegroundWindow.restype = W.HWND; u.GetShellWindow.restype = W.HWND
if len(sys.argv) > 1:
    import tkinter; r = tkinter.Tk(); r.title("probe"); r.geometry("300x200+500+300"); r.update(); r.lift()
    h = u.GetAncestor(W.HWND(r.winfo_id()), 2); print(h, flush=True)
    import threading, queue; q = queue.Queue(); threading.Thread(target=lambda: [q.put(l) for l in sys.stdin], daemon=True).start()
    def poll():
        while not q.empty(): q.get(); u.SetForegroundWindow(W.HWND(h)); time.sleep(.15); print(int(u.GetForegroundWindow() == h), flush=True)
        r.after(10, poll)
    poll(); r.mainloop(); sys.exit()
class M(ctypes.Structure): _fields_ = [("dx", W.LONG), ("dy", W.LONG), ("d", W.DWORD), ("f", W.DWORD), ("t", W.DWORD), ("e", ctypes.c_size_t)]
class I(ctypes.Structure): _fields_ = [("type", W.DWORD), ("m", M)]
def mouse(f): i = I(0, M(0, 0, 0, f, 0, 0)); return u.SendInput(1, ctypes.byref(i), ctypes.sizeof(I))
def pid(h): p = W.DWORD(); t = u.GetWindowThreadProcessId(W.HWND(h), ctypes.byref(p)); return p.value
def cls(h): b = ctypes.create_unicode_buffer(99); u.GetClassNameW(W.HWND(h), b, 99); return b.value
def host(p):
    h = k.OpenProcess(0x1000, False, p); v = ctypes.c_size_t(); s = nt.NtQueryInformationProcess(W.HANDLE(h), 49, ctypes.byref(v), ctypes.sizeof(v), None); k.CloseHandle(h); return (hex(s & 0xffffffff), v.value & ~3)
def allow(p): ctypes.set_last_error(0); ok = u.AllowSetForegroundWindow(W.DWORD(p)); return f"{'yes' if ok else 'no'}({ctypes.get_last_error()})"
a = subprocess.Popen([sys.executable, __file__, "window"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); A = int(a.stdout.readline()); time.sleep(1)
tally = collections.defaultdict(list)
for kind, cmd in (("classic", ["conhost.exe", "cmd.exe", "/c", "ping -n 20 127.0.0.1 >nul"]), ("default", None)):
    for to in ("nobody", "window's", "host's", "shell's", "own") * 4:
        u.SetWindowPos(W.HWND(A), W.HWND(-1), 0, 0, 0, 0, 0x13); u.SetWindowPos(W.HWND(A), W.HWND(-2), 0, 0, 0, 0, 0x13); u.SetCursorPos(650, 420); mouse(2); mouse(4); time.sleep(.4)
        had = u.GetForegroundWindow() == A
        c = subprocess.Popen(cmd) if cmd else subprocess.Popen(["cmd.exe", "/c", "ping -n 20 127.0.0.1 >nul"], creationflags=0x10)
        end = time.time() + 4
        while u.GetForegroundWindow() in (A, None) and time.time() < end: time.sleep(.01)
        time.sleep(.4); f = u.GetForegroundWindow(); p = pid(f); h = host(p)
        target = {"nobody": 0, "window's": p, "host's": h[1] or (c.pid if cmd else 0), "shell's": pid(u.GetShellWindow()), "own": os.getpid()}[to]
        said = "-"
        if to != "nobody": said = f"{allow(target)} then {mouse(1)} {allow(target)}"
        a.stdin.write("go\n"); a.stdin.flush(); came = a.stdout.readline().strip()
        tally[kind, to].append(came); print(kind, "had" if had else "HADN'T", "| front", cls(f), p, "popen", c.pid, "host", h, "| to", to, target, said, "| came", came, flush=True)
        u.PostMessageW(W.HWND(f), 0x10, 0, 0) if f != A else None; c.kill(); time.sleep(.5)
a.kill()
for x, v in tally.items(): print("RESULT", *x, "came", v.count("1"), "of", len(v))
