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
for how in ("beside their window",) * 4:
    c = start(full=True); w = Web(); a = str(w.pid); over = None
    try:
        c.look(a); over = clicks.Person(); time.sleep(.5); print("P TOWN their front", over.front(), flush=True); mine = clicks.Beside(w).windows()[0]
        if how == "beside their window": u.SetWindowPos(t.HWND(over.window), None, 620, 420, 390, 290, 0x10); u.SetWindowPos(t.HWND(mine), t.HWND(over.window), 0, 0, 0, 0, 0x13)
        time.sleep(1.5)
        def go():
            end = time.time() + 20
            while not w.state["spot"] and time.time() < end: time.sleep(.005)
            x, y = w.state["spot"]
            if how == "over their window": u.SetWindowPos(t.HWND(mine), t.HWND(-1), 0, 0, 0, 0, 0x13)
            print(f"P TOWN {time.time():.3f} click, there lies", name(clicks.at(x, y)), flush=True); clicks.click(x, y)
        g = threading.Thread(target=go); g.start(); ok, out, ms = c.act(a, ("choose", "Tardy", "Tardy C")); g.join(); time.sleep(.8)
        log = pathlib.Path("C:/Users/Public/shut.log"); print("P SHUT", *log.read_text().splitlines() if log.exists() else ["nothing"], sep="\n P   ", flush=True); log.unlink(missing_ok=True)
        said(f"TOWN {how}: {ms} ms {w.state['late_focus']!r} town {w.state['town']!r} escapes {w.state['escapes']} {[(e['t'], e['on'], e.get('key')) for e in w.state['events'][-7:]]} {out[:160]}")
    except Exception as x: print("P TOWN failed", repr(x), flush=True)
    finally:
        if over: over.p.kill()
        w.close(); mcp.stop()
on = False; mcp.not_confirmed(); sys.exit(0)
