"""Throwaway: does Chrome come forward at the first focus because another window of it was used last? And Town's click."""
import ctypes, ctypes.wintypes as t, pathlib, sys, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks, mcp
from mcp import start
from web import Web
u = clicks.u; zero = time.time()
def name(h):
    c, n, p = ctypes.create_unicode_buffer(80), ctypes.create_unicode_buffer(60), t.DWORD(); u.GetClassNameW(t.HWND(h), c, 80); u.GetWindowTextW(t.HWND(h), n, 60); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); return f"{h}:{c.value[:16]}:{n.value[:12]}"
class G(ctypes.Structure): _fields_ = [("cb", t.DWORD), ("flags", t.DWORD), *((n, t.HWND) for n in ("active", "focus", "capture", "menu", "move", "caret")), ("r", t.RECT)]
def thread(h):
    g = G(cb=ctypes.sizeof(G)); u.GetGUIThreadInfo(u.GetWindowThreadProcessId(t.HWND(h), None), ctypes.byref(g)); return (g.active, g.focus)
moves, on = [], True
def eyes():
    was = -1
    while on:
        h = u.GetForegroundWindow() or 0
        if h != was: moves.append((round(time.time() - zero, 3), name(h) if h else "none")); was = h
        time.sleep(.001)
def said(what):
    global moves
    print(f"P {round(time.time() - zero, 3)} {what} | {moves}", flush=True); moves = []
threading.Thread(target=eyes, daemon=True).start()
for turn in range(4):
    for worked in (False,):
        for shut in (True,):
            for still in (.2, 3):
                tag = f"{'worked meanwhile' if worked else 'did nothing'}, {'closed' if shut else 'open'}, still {still} s, {turn}"
                c = start(full=True); w = Web(); a = str(w.pid); b = None; over = None
                try:
                    c.look(a); b = clicks.Beside(w); b.on = False; b.__enter__(); clicks.click(600, 520); time.sleep(.4)
                    if worked:
                        for n in range(2): c.act(a, ("type", "Version", f"1.{n}")); time.sleep(.3)
                    if shut: b.__exit__()
                    else: u.SetWindowPos(t.HWND(b.window), t.HWND(-2), 0, 0, 0, 0, 0x13)
                    over = clicks.Person(); time.sleep(.5); front = over.front(); time.sleep(still - .2); hs = b.windows()
                    said(f"{tag}: front {front}, Chrome's in order {[name(h) for h in hs]}, its active and focus {thread(hs[0])}"); had = len(w.state.get("heard", [])); ok, out, ms = c.act(a, ("type", "Version", "3.0")); time.sleep(1.2)
                    said(f"{tag}: typed {ok} {ms} ms, STAYED {u.GetForegroundWindow() == over.window}, front {name(u.GetForegroundWindow())}, heard {w.state.get('heard', [])[had:]}")
                except Exception as x: print("P", tag, "failed", repr(x), flush=True)
                finally:
                    if over: over.p.kill()
                    w.close(); mcp.stop()
on = False; mcp.not_confirmed(); sys.exit(0)
