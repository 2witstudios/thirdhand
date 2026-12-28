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
for turn in range(2):
    for last in ("only window", "theirs", "agent's"):
        for still in (.2, 3):
            tag = f"last used {last}, still {still} s, {turn}"
            c = start(full=True); w = Web(); a = str(w.pid); b = None; over = None
            try:
                c.look(a); time.sleep(.5)
                if last != "only window":
                    b = clicks.Beside(w); b.on = False; b.__enter__(); clicks.click(600, 520); time.sleep(.4); u.SetWindowPos(t.HWND(b.window), t.HWND(-2), 0, 0, 0, 0, 0x13)
                if last == "agent's":
                    mine = [h for h in b.windows() if h != b.window][0]; u.SetWindowPos(t.HWND(mine), None, 0, 0, 0, 0, 0x13); clicks.click(250, 690); time.sleep(.4)
                over = clicks.Person(); time.sleep(.5); said(f"{tag}: set up")
                for n in range(2):
                    front = over.front(); time.sleep(still - .2); hs = b.windows() if b else clicks.Beside(w).windows()
                    said(f"{tag} {n}: front {front}, Chrome's in order {[name(h) for h in hs]}, its active and focus {thread(hs[0])}"); had = len(w.state["heard"]); ok, out, ms = c.act(a, ("type", "Version", f"3.{n}")); time.sleep(.8)
                    said(f"{tag} {n}: typed {ok} {ms} ms, front {name(u.GetForegroundWindow())}, heard {w.state['heard'][had:]}")
            except Exception as x: print("P", tag, "failed", repr(x), flush=True)
            finally:
                if over: over.p.kill()
                w.close(); mcp.stop()
for how in ("over their window", "beside their window") * 2:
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
            print("P TOWN there lies", name(clicks.at(x, y)), flush=True); clicks.click(x, y)
        g = threading.Thread(target=go); g.start(); ok, out, ms = c.act(a, ("choose", "Tardy", "Tardy C")); g.join(); time.sleep(.8)
        said(f"TOWN {how}: {ms} ms {w.state['late_focus']!r} town {w.state['town']!r} escapes {w.state['escapes']} {[(e['t'], e['on'], e.get('key')) for e in w.state['events'][-7:]]} {out[:160]}")
    except Exception as x: print("P TOWN failed", repr(x), flush=True)
    finally:
        if over: over.p.kill()
        w.close(); mcp.stop()
on = False; mcp.not_confirmed(); sys.exit(0)
