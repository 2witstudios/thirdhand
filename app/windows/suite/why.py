"""An app asks "Delete these files?" in a message box of the system's while it is told that a box is ticked. An agent has to see the question soon, press its
answer once, and go on after. If the person answers it first, no press of the agent's lands anywhere. And a plain "Yes" is asked about as what it does. The
app's own record decides. `PROOF` is a checkout with proof/apps built.  usage: boxes.py APP...
"""
import ctypes, json, os, pathlib, random, re, subprocess, sys, threading, time
import here, mcp
from order import switch_to, t, u
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_ASKS"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
u.GetDlgItem.restype = t.HWND
ROUNDS, RACES, SOON = 4, 6, 3000
SHOWN = re.compile(r'dialog "Check"\n \[e\d+\] button "Yes"\n \[(e\d+)\] button "No"\n \[e\d+\] button "Help"\n text "Delete these files\?"')
wrong = []
def says(name, bad, out): wrong.extend(f"{name}: {w}: {out}" for w, so in bad.items() if so)
def answers_no():
    """The person: comes to the box and clicks on No."""
    box = u.FindWindowW("#32770", "Check"); switch_to(box); time.sleep(.1); r = t.RECT(); u.GetWindowRect(t.HWND(u.GetDlgItem(t.HWND(box), 7)), ctypes.byref(r))
    u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
said = lambda app: [r["value"] for r in app.rows() if r["what"] == "said"]


class GUI(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), ("active", t.HWND), ("focus", t.HWND), ("capture", t.HWND), ("menu", t.HWND), ("move", t.HWND), ("caret", t.HWND), ("r", t.RECT)]
u.WindowFromPoint.restype = u.GetAncestor.restype = t.HWND
def called(h):
    if not h: return "-"
    a, b = ctypes.create_unicode_buffer(64), ctypes.create_unicode_buffer(64); u.GetClassNameW(t.HWND(h), a, 64); u.GetWindowTextW(t.HWND(h), b, 64); return f"{a.value}:{b.value}"
def state(at=""):
    box = u.FindWindowW("#32770", "Check"); g = GUI(size=ctypes.sizeof(GUI)); th = u.GetWindowThreadProcessId(t.HWND(box), None) if box else 0; u.GetGUIThreadInfo(th, ctypes.byref(g)); p = t.POINT(); u.GetCursorPos(ctypes.byref(p))
    print(f"   {at}: box {bool(box)}, front {called(u.GetForegroundWindow())}, active {called(g.active)}, focus {called(g.focus)}, capture {called(g.capture)}, flags {g.flags}, under the pointer {called(u.WindowFromPoint(p))}", flush=True)
def old():
    box = u.FindWindowW("#32770", "Check"); no = u.GetDlgItem(t.HWND(box), 7); r = t.RECT(); k = ctypes.windll.kernel32
    me, them = k.GetCurrentThreadId(), u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow()), None)
    u.AttachThreadInput(me, them, True); print("   set", u.SetForegroundWindow(t.HWND(box))); u.AttachThreadInput(me, them, False); time.sleep(.1); state("before their click")
    u.GetWindowRect(t.HWND(no), ctypes.byref(r)); u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
elsewhere = u.GetForegroundWindow()
def looks(): switch_to(u.FindWindowW("#32770", "Check")); time.sleep(.5); switch_to(elsewhere)
elsewhere = u.GetForegroundWindow()
def looks(): switch_to(u.FindWindowW("#32770", "Check")); time.sleep(.5); switch_to(elsewhere)
WAYS = {"the agent alone": lambda: None, "they only come to it": lambda: switch_to(u.FindWindowW("#32770", "Check")), "they come and go elsewhere again": looks, "they answer, joined to the front's thread": old}
c = mcp.start(full=True)
for name in sys.argv[1:]:
    for way, do in WAYS.items():
        for n in range(3):
            app = check.App(name)
            try:
                print(f"## {name}: {way}", flush=True); state("before"); seen = c.act(app.id, ("click", "Ask"))[1]; yes = re.search(r'\[(e\d+)\] button "Yes"', seen); state("asked")
                if not yes: print("   no question:", seen[:300]); continue
                do(); time.sleep(.4); print("   they got", said(app)); state("they did"); out = c.act(app.id, ("click", yes[1]))[1]; time.sleep(.5); print("   said", said(app), "//", out[:330].replace("\n", " / "), flush=True); state("after")
            finally: app.close()
mcp.stop()
