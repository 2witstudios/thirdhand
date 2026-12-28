"""An agent opened a menu in an app. The person clicks from another app into their field in another window of the first one, presses End and x, and x never arrives.
How often with the program in BUILT, and where did it go? The app writes down what it gets, the other app writes down each key and click it gets, and who is in front is
noted every 2 ms from before the click until a second after.

  lost_letter.py NAME [SECONDS]     NAME is only written into the lines
"""
import collections, ctypes, os, pathlib, random, sys, tempfile, threading, time
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
import here, mcp, order
ELSE = pathlib.Path(tempfile.gettempdir()) / f"else-{os.getpid()}.txt"; ELSE.write_text("")
order.MADE = order.MADE.replace("; w.mainloop()", f"""
import time
def note(what): open({str(ELSE)!r}, 'a').write(f'{{time.time():.4f}} {{what}}\\n')
w.bind_all('<Key>', lambda e: note('key ' + e.keysym)); w.bind_all('<Button>', lambda e: note('click')); w.bind('<FocusIn>', lambda e: note('front')); w.bind('<FocusOut>', lambda e: note('front lost'))
w.mainloop()""")
from order import Order, t, u
from typist import click, find_field, title
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME, SECONDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 200
u.WindowFromPoint.restype = u.GetAncestor.restype = t.HWND; u.WindowFromPoint.argtypes = [t.POINT]
def cls(h): b = ctypes.create_unicode_buffer(80); h and u.GetClassNameW(t.HWND(h), b, 80); return b.value
def called(h): b = ctypes.create_unicode_buffer(80); h and u.GetWindowTextW(t.HWND(h), b, 80); return f"{b.value or '-'} ({cls(h)})" if h else "nobody"
class Gui(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD)] + [(n, t.HWND) for n in ("active", "focus", "capture", "menu", "moved", "caret")] + [("box", t.RECT)]
def inside():
    """The active window and the one with the keyboard, in the thread that has the front."""
    g = Gui(ctypes.sizeof(Gui)); return (g.active, g.focus) if u.GetGUIThreadInfo(0, ctypes.byref(g)) else (None, None)
class Front(threading.Thread):
    """Each change of who is in front, which of its windows is active and what has the keyboard there, as it is met."""
    def __init__(self): super().__init__(daemon=True); self.on, self.seen = True, []; self.start()
    def run(self):
        last = ()
        while self.on:
            now = (u.GetForegroundWindow(), *inside())
            if now != last: last = now; self.seen.append((time.time(), *now))
            time.sleep(.0005)
    def stop(self): self.on = False; self.join()
def hx(h): return f"{h or 0:x}"
def key(vk, extended=0): s = u.MapVirtualKeyW(vk, 0); u.keybd_event(vk, s, extended, 0); u.keybd_event(vk, s, extended | 2, 0)
def value(): return next((r["value"] for r in reversed(app.rows()) if r["control"] == "Theirs" and r["what"] == "changed"), "")
c = mcp.start(full=True); app = check.App("winui"); laid = Order(u.FindWindowW(None, "Proof winui")); total, n, began = collections.Counter(), 0, time.time()
try:
    field = find_field(app)
    while time.time() - began < SECONDS:
        n += 1; by = "nobody" if n % 6 == 0 else "the agent"; gap = random.uniform(.02, .15); laid.leave(); answer = time.time(); is_open = True
        if by == "the agent": is_open = any("Refresh" in c.act(app.id, ("click", "Actions"))[1] for _ in range(2)); answer = time.time()
        if title() != "Else": total[by, f"not counted, they were in {title()[:30]}"] += 1; continue
        if not is_open: total[by, "not counted, no menu opened"] += 1; continue
        was = value(); before, other = len(app.rows()), len(ELSE.read_text()); under = u.WindowFromPoint(t.POINT(*field)); under = f"{called(under)} in {called(u.GetAncestor(t.HWND(under), 2))}"
        front = Front(); time.sleep(.01); clicked = time.time(); click(*field); time.sleep(gap); end = time.time(); key(35, 1); time.sleep(.15); x = time.time(); key(ord("X")); time.sleep(.15)
        soon = value()
        if soon == was: time.sleep(1)
        now = value(); front.stop(); total[by, "arrived" if soon != was else "arrived LATE" if now != was else "LOST"] += 1
        rel = lambda at: f"{(at - clicked) * 1000:.0f} ms"
        said = [(rel(at), called(f), "" if a == f else f"active {called(a)}", f"focus {hx(k)} {cls(k)}") for at, f, a, k in front.seen]
        print(f"ROUND {NAME} {n} {by} {'arrived' if soon != was else 'LATE' if now != was else 'LOST'} | answered {rel(answer)}, End {rel(end)}, x {rel(x)} | {said}", flush=True)
        if soon != was: key(8); time.sleep(.05); continue
        print(f"GONE {NAME} round {n}, {by}'s menu, {'came late' if now != was else 'LOST'}: step answered {rel(answer)}, clicked 0 on {under}, End {rel(end)}, x {rel(x)}\n  front: {said}\n  the app: {[(r['what'], r['control'], str(r['value'])[-14:], rel(r['at'] / 1e6)) for r in app.rows()[before:]]}\n  the other app: {[(rel(float(l.split(' ', 1)[0])), l.split(' ', 1)[1]) for l in ELSE.read_text()[other:].splitlines()]}\n  the menu still open: {'Refresh' in c.look(app.id)[1]}", flush=True)
finally: laid.close(); app.close(); mcp.stop()
print(f"TOTAL {NAME}, {n} rounds: {dict(total)}", flush=True)
