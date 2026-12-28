"""Throwaway: who is in front, and when, while another app is the person's and the agent works in a page."""
import ctypes, ctypes.wintypes as t, os, pathlib, sys, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks, mcp
from mcp import start
from web import Web
u = clicks.u; zero = time.time()
def name(h):
    c, n, p = ctypes.create_unicode_buffer(80), ctypes.create_unicode_buffer(60), t.DWORD(); u.GetClassNameW(t.HWND(h), c, 80); u.GetWindowTextW(t.HWND(h), n, 60); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); return f"{h}:{c.value}:{n.value}:{p.value}"
moves, on = [], True
def eyes():
    was = -1
    while on:
        h = u.GetForegroundWindow() or 0
        if h != was: moves.append((round(time.time() - zero, 3), name(h) if h else "none")); was = h
        time.sleep(.001)
def said(what):
    global moves
    print(f"{round(time.time() - zero, 3)} {what} | {moves}", flush=True); moves = []
threading.Thread(target=eyes, daemon=True).start()
def rounds(c, w, a, tag):
    over = clicks.Person(); print(tag, "their window", over.window, "chrome", w.pid, flush=True); time.sleep(.5); said("their app is up")
    try:
        for n in range(3):
            front = over.front(); lies = name(clicks.at(985, 685)); said(f"{tag} {n}: clicked, front {front}, at the spot lies {lies}")
            had = len(w.state["heard"])
            c.act(a, ("type", "Version", f"3.{n}")); said(f"{tag} {n}: Version"); time.sleep(.5); said(f"{tag} {n}: Version, later")
            c.act(a, ("type", "Phrase", f"Hi {n}")); time.sleep(.5); said(f"{tag} {n}: Phrase {w.state['heard'][had:]}")
    finally: over.p.kill(); time.sleep(.5); said(f"{tag} their app is gone")
for who, keys in (("fresh", None), ("types letters", (0x45,)), ("clicks", ())):
    c = start(full=True); w = Web(); a = str(w.pid)
    try:
        c.look(a); said(f"{who}: started")
        if keys is not None:
            with (clicks.Types(w, *keys) if keys else clicks.Beside(w)) as b:
                for n in range(2): c.act(a, ("type", "Version", f"1.{n}")); time.sleep(.4)
                said(f"{who}: beside"); b.on = False; b.thread.join()
            said(f"{who}: beside is over"); time.sleep(.5)
        rounds(c, w, a, who)
        if who == "fresh":
            over = clicks.Person(); time.sleep(.5); over.front(); had = w.state["late_focus"]
            def go():
                end = time.time() + 20
                while not w.state["spot"] and time.time() < end: time.sleep(.005)
                x, y = w.state["spot"]; lies = name(clicks.at(x, y)); h = [h for h in clicks.Beside(w).windows()]; r = t.RECT(); u.GetWindowRect(t.HWND(h[0]), ctypes.byref(r)); k = clicks.Beside(w).windows()
                print("TOWN spot", (x, y), "there lies", lies, "chrome's", [name(i) for i in k], (r.left, r.top, r.right, r.bottom), flush=True)
                u.SetWindowPos(t.HWND(h[0]), t.HWND(-1), 0, 0, 0, 0, 0x13); print("TOWN raised, there lies", name(clicks.at(x, y)), flush=True); on = clicks.click(x, y); print("TOWN clicked on", name(on), flush=True); time.sleep(.3); print("TOWN front", name(u.GetForegroundWindow()), w.state["late_focus"], [(e["t"], e["on"], e["x"] if "x" in e else "", e.get("y")) for e in w.state["events"][-6:]], flush=True); u.SetWindowPos(t.HWND(h[0]), t.HWND(-2), 0, 0, 0, 0, 0x13)
            g = threading.Thread(target=go); g.start(); ok, out, ms = c.act(a, ("choose", "Tardy", "Tardy C")); g.join(); time.sleep(.7); said(f"TOWN {ms} {w.state['late_focus']} {w.state['town']} {out[:200]}"); over.p.kill()
    except Exception as x: print(who, "failed", repr(x), flush=True)
    finally: w.close(); mcp.stop()
on = False; mcp.not_confirmed(); sys.exit(0)
