"""Trial: which thread really has an older console's window, by three ways, and whether joining that one lets another window come forward after a key of the person's.
named: the one Windows names. ime: the one of the hidden window that Windows makes for it. active: the one among all whose active window it is. event: the one that the change of the front is told of."""
import collections, ctypes, os, random, statistics, subprocess, sys, threading, time
from ctypes import wintypes as t
import clicks
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
u, k, imm, H = ctypes.windll.user32, ctypes.windll.kernel32, ctypes.windll.imm32, ctypes.c_void_p; imm.ImmGetDefaultIMEWnd.restype = k.CreateToolhelp32Snapshot.restype = H; imm.ImmGetDefaultIMEWnd.argtypes = [H]; u.GetForegroundWindow.restype = H
class Thread(ctypes.Structure): _fields_ = [("size", t.DWORD), ("use", t.DWORD), ("id", t.DWORD), ("owner", t.DWORD), ("base", t.LONG), ("delta", t.LONG), ("flags", t.DWORD)]
class Gui(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), ("active", H), ("focus", H), ("capture", H), ("menu", H), ("move", H), ("caret", H), ("rect", t.RECT)]
names = {}
def name(pid):
    if pid not in names: names[pid] = subprocess.run(["tasklist", "/fi", f"pid eq {pid}", "/fo", "csv", "/nh"], capture_output=True, text=True).stdout.split(",")[0].strip('"\n ')
    return names[pid]
def of(h): p = t.DWORD(); n = u.GetWindowThreadProcessId(H(h), ctypes.byref(p)) if h else 0; return n, p.value
def ime(h): return of(imm.ImmGetDefaultIMEWnd(H(h)))
def active(h):
    s, e, found = k.CreateToolhelp32Snapshot(4, 0), Thread(size=ctypes.sizeof(Thread)), (0, 0); more = k.Thread32First(H(s), ctypes.byref(e))
    while more:
        g = Gui(size=ctypes.sizeof(Gui))
        if u.GetGUIThreadInfo(e.id, ctypes.byref(g)) and g.active == h: found = (e.id, e.owner); break
        more = k.Thread32Next(H(s), ctypes.byref(e))
    k.CloseHandle(H(s)); return found
heard = {}
def listen():
    @ctypes.WINFUNCTYPE(None, H, t.DWORD, H, t.LONG, t.LONG, t.DWORD, t.DWORD)
    def on(_, event, h, obj, child, thread, at): heard[h] = thread
    u.SetWinEventHook.argtypes = [t.DWORD, t.DWORD, H, H, t.DWORD, t.DWORD, t.DWORD]; u.SetWinEventHook(3, 3, None, ctypes.cast(on, H), 0, 0, 0); m = t.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: pass
threading.Thread(target=listen, daemon=True).start()
WAYS = {"named": of, "ime": ime, "active": active, "event": lambda h: (heard.get(h, 0), 0)}
target = clicks.Person(); c = subprocess.Popen([r"C:\Windows\System32\conhost.exe", "cmd.exe", "/k", "title theirs"], creationflags=0x10); time.sleep(2); found = []
def cls(h): b = ctypes.create_unicode_buffer(100); u.GetClassNameW(H(h), b, 100); return b.value
u.EnumWindows(clicks.EACH(lambda h, _: bool(cls(h) == "ConsoleWindowClass" and u.IsWindowVisible(H(h)) and found.append(h)) or True), 0)
def title(h): b = ctypes.create_unicode_buffer(200); u.GetWindowTextW(H(h), b, 200); return b.value
h = next(w for w in found if "theirs" in title(w)); u.PeekMessageW(ctypes.byref(t.MSG()), None, 0, 0, 0); me = k.GetCurrentThreadId(); SUM, TOOK = collections.defaultdict(collections.Counter), collections.defaultdict(list)
def reset():
    """The person clicks in the console and presses a key there."""
    u.SetWindowPos(H(h), H(-1), 40, 40, 900, 500, 0); u.SetWindowPos(H(h), H(-2), 0, 0, 0, 0, 3); clicks.click(500, 48); time.sleep(.15); [u.keybd_event(0x20, 0, f, 0) for f in (0, 2)]; time.sleep(.4); return u.GetForegroundWindow() == h
for n in range(20):
    for way in random.sample(list(WAYS), 4):
        if not reset(): SUM[way]["the console wasn't in front"] += 1; continue
        began = time.perf_counter(); thread, pid = WAYS[way](h); TOOK[way].append((time.perf_counter() - began) * 1000); alone = bool(u.SetForegroundWindow(H(target.window))); time.sleep(.05); already = u.GetForegroundWindow() == target.window
        joined = bool(thread and u.AttachThreadInput(me, thread, True)); u.BringWindowToTop(H(target.window)); u.SetForegroundWindow(H(target.window)); joined and u.AttachThreadInput(me, thread, False); time.sleep(.1); came = u.GetForegroundWindow() == target.window
        SUM[way][f"thread of {name(pid) if pid else 'process not told'}, joined {joined}, came {came}" + (", without it already" if already else "")] += 1
for way in WAYS: print(f"SUM {way}: {dict(SUM[way])}; took {statistics.median(TOOK[way] or [0]):.2f} ms, longest {max(TOOK[way] or [0]):.2f}", flush=True)
target.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", str(c.pid)], capture_output=True)
