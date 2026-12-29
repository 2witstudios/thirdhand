"""boxes.py had a round in which none of the five letters came where they belong. The person clicks into their own window of an app a tenth of a second after its question is up, and
types. Here the same again and again, in turns with thirdhand and without it (the box is ticked by a posted BM_CLICK of the test's own), and it is written down where each letter went.
  letters.py APP SECONDS"""
import collections, ctypes, os, pathlib, subprocess, sys, threading, time
import here, mcp
from order import switch_to, t, u
import typist
from typist import find_field, shown, click
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_ASKS"] = os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
class Gui(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), *[(n, t.HWND) for n in "active focus capture menu move caret".split()], ("rc", t.RECT)]
u.GetForegroundWindow.restype = u.FindWindowW.restype = t.HWND
def what(h):
    if not h: return "none"
    a, b = ctypes.create_unicode_buffer(40), ctypes.create_unicode_buffer(60); u.InternalGetWindowText(t.HWND(h), a, 40); u.GetClassNameW(t.HWND(h), b, 60); return f"{a.value!r}({b.value[:28]})"
def where():
    f = u.GetForegroundWindow(); g = Gui(ctypes.sizeof(Gui)); u.GetGUIThreadInfo(u.GetWindowThreadProcessId(t.HWND(f), None), ctypes.byref(g)); return f"front {what(f)} active {what(g.active)} focus {what(g.focus)} capture {what(g.capture)}"
seen, on = [], [True]
def look():
    was = None
    while on[0]:
        w = where()
        if w != was: seen.append((time.time(), w)); was = w
        time.sleep(.001)
threading.Thread(target=look, daemon=True).start()
def key(vk, ext=0): u.keybd_event(vk, u.MapVirtualKeyW(vk, 0), ext, 0); time.sleep(.03 if not ext else 0); u.keybd_event(vk, u.MapVirtualKeyW(vk, 0), 2 | ext, 0)
def ask_box():
    found = []; E = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
    def child(h, _): found.append(h) if what(h).startswith("'Ask'") else None; return True
    def top(h, _):
        p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); u.EnumChildWindows(t.HWND(h), E(child), 0) if p.value in pids else None; return True
    u.EnumWindows(E(top), 0); return found[0] if found else None
name, ends = sys.argv[1], time.time() + int(sys.argv[2]); c = mcp.start(full=True); app = check.App(name); field = find_field(app)
p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(u.FindWindowW(None, "Theirs")), ctypes.byref(p)); pids = {p.value}; raw = ask_box(); print("the box itself:", raw, flush=True); score, n, printed = collections.Counter(), 0, collections.Counter()
def answer(way):
    box = u.FindWindowW("#32770", "Check")
    if box and way == "thirdhand": c.act(app.id, ("click", "Yes"))
    end = time.time() + 3
    while (box := u.FindWindowW("#32770", "Check")) and time.time() < end: u.PostMessageW(t.HWND(box), 0x111, 6, None) if way != "thirdhand" else None; time.sleep(.05)
try:
    while time.time() < ends:
        ways = [w for w in ("thirdhand", "without") if raw or w == "thirdhand"]
        for way in ways if n % 2 == 0 else ways[::-1]:
            switch_to(u.GetShellWindow()); time.sleep(.3); tick = (lambda: c.act(app.id, ("click", "Ask"))) if way == "thirdhand" else (lambda: (u.PostMessageW(t.HWND(raw), 0xF5, 0, 0), time.sleep(.15)))
            if raw and not u.SendMessageW(t.HWND(raw), 0xF0, 0, 0): u.PostMessageW(t.HWND(raw), 0xF5, 0, 0); time.sleep(.3); answer(way)  # each round begins with the box ticked
            tick(); past = app.rows(); began = time.time(); marks = []; asked = []
            def comes():
                end = time.time() + 5
                while not u.FindWindowW("#32770", "Check") and time.time() < end: time.sleep(.001)
                asked.append(bool(u.FindWindowW("#32770", "Check"))); marks.append(("box", time.time())); time.sleep(.1); marks.append(("click", time.time())); click(*field); time.sleep(.05); marks.append(("End", time.time())); key(35, 1); time.sleep(.2)
                for l in "ABCDE": marks.append((l, time.time())); key(ord(l)); time.sleep(.06)
            them = threading.Thread(target=comes); them.start(); tick(); them.join(); time.sleep(.3); rows = app.rows(); new = rows[len(past):]; was, now = shown(past), shown(rows)
            good = now == (was + "abcde")[-200:] and sum(r["control"] == "Theirs" and r["what"] == "changed" for r in new) == 5; kind = "no question" if not asked[0] else "whole" if good else "ASTRAY"; score[way, kind] += 1; ms = lambda x: round((x - began) * 1000)
            if kind != "whole" or printed[way] < 2:
                printed[way] += 1; print(f"{kind} {way} round {n}: before …{was[-12:]!r}, after …{now[-12:]!r}; marks {[(m, ms(a)) for m, a in marks]}\n  WHERE {[(ms(a), w) for a, w in seen if a > began - .4]}\n  ROWS {new[-14:]}", flush=True)
            answer(way)
        n += 1; del seen[:-1]
        if n % 25 == 0: print(f"after {n}: {dict(score)}", flush=True)
finally: on[0] = False; print("TOTAL", name, dict(score), flush=True); app.close(); mcp.stop()
