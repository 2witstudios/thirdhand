"""Which ways of using a WPF control from behind are heard by its app, and what each costs the person who types in front.

  ways.py ROUNDS KIND...    KIND: check, toggle, radio, tab, row, field

Each way is tried ROUNDS times on one app. The app's own record decides. Hosted Windows machines only; needs `pip install comtypes`.
"""
import collections, ctypes, json, os, sys, time
from ctypes import wintypes as t
# Before the path below: bench has a typing.py of its own.
from comtypes.client import CreateObject, GetModule
GetModule("UIAutomationCore.dll")
import comtypes.gen.UIAutomationClient as U
os.environ["PROOF_WINDOW"] = "ways"
sys.path[:0] = ["proof/witness"]
from drive import HOSTED, Witness, here
from check import App

u, k = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"); u.SetProcessDPIAware()
u.SetCapture.argtypes = [t.HWND]; u.PostMessageW.argtypes = u.SendMessageW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM]; u.ScreenToClient.argtypes = [t.HWND, ctypes.POINTER(t.POINT)]
u.GetWindowThreadProcessId.argtypes = [t.HWND, ctypes.POINTER(t.DWORD)]; u.FindWindowW.restype = t.HWND
uia = CreateObject(U.CUIAutomation8, interface=U.IUIAutomation2); uia.AutoSetFocus = False  # as our hands have it. On, each pattern moves the focus first, and the app came to the front (run 52234504881)
CONTROLS = {"check": ["Newsletter"], "toggle": ["Bold"], "radio": ["Weekly", "Monthly"], "tab": ["Details", "General"], "row": [f"Parcel {n}" for n in range(1001, 1009)], "field": ["City"]}

def pattern(e, number, kind): return e.GetCurrentPattern(number).QueryInterface(kind)
def old(e): return pattern(e, 10018, U.IUIAutomationLegacyIAccessiblePattern)
def by_pattern(h, e, n):
    if kind in ("check", "toggle"): pattern(e, 10015, U.IUIAutomationTogglePattern).Toggle()
    elif kind == "field": pattern(e, 10002, U.IUIAutomationValuePattern).SetValue(f"Porto {n}")
    else: pattern(e, 10010, U.IUIAutomationSelectionItemPattern).Select()
def by_default(h, e, n): old(e).DoDefaultAction()
def place(h, e):
    r = e.CurrentBoundingRectangle; p = t.POINT((r.left + min(r.right, r.left + 60)) // 2, (r.top + r.bottom) // 2); u.ScreenToClient(h, ctypes.byref(p)); return p.y << 16 | p.x & 0xFFFF
def by_posted_click(h, e, n):
    at = place(h, e)
    for m, w in ((0x200, 0), (0x201, 1), (0x202, 0)): u.PostMessageW(h, m, w, at)
def by_joined_click(h, e, n):
    """A click that is sent while we share the app's input: with the mouse caught for its window and the button down, as WPF asks both of the system."""
    at, me, its, keys = place(h, e), k.GetCurrentThreadId(), u.GetWindowThreadProcessId(h, None), (ctypes.c_ubyte * 256)()
    if not u.AttachThreadInput(me, its, True): raise OSError("not joined")
    try:
        u.GetKeyboardState(keys); u.SetCapture(h); u.SendMessageW(h, 0x200, 0, at)
        keys[1] = 0x80; u.SetKeyboardState(keys); u.SendMessageW(h, 0x201, 1, at)
        keys[1] = 0; u.SetKeyboardState(keys); u.SendMessageW(h, 0x202, 0, at)
    finally: u.ReleaseCapture(); u.AttachThreadInput(me, its, False)
def space(h):
    u.PostMessageW(h, 0x100, 0x20, 0x390001); u.PostMessageW(h, 0x101, 0x20, 0xC0390001 - (1 << 32))
def by_focus_and_space(h, e, n): e.SetFocus(); space(h)
def by_old_focus_and_space(h, e, n): old(e).Select(1); space(h)
def then_leaves(h, e, n): by_pattern(h, e, n); old(find(h, "Newsletter")).Select(1)
def find(h, name): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30005, name))
CLICKS = {"the pattern": by_pattern, "the older default action": by_default, "a posted click": by_posted_click, "a click while joined": by_joined_click}
KEYS = {"focus, then Space": by_focus_and_space, "the older focus, then Space": by_old_focus_and_space}
WAYS = {**{x: {**CLICKS, **KEYS} for x in ("check", "toggle", "radio")}, "tab": CLICKS, "row": CLICKS, "field": {"the pattern": by_pattern, "the pattern, then the focus elsewhere": then_leaves}}

def tried(h, app, name, way, do, n):
    before = len(app.rows()); end = time.time() + .4; wrong = ""
    try: do(h, find(h, name), n)
    except Exception as x: wrong = f"{type(x).__name__} {x}"[:120]
    while True:  # to the end, or a second click would be missed
        rows = [(r["what"], r["control"]) for r in app.rows()[before:]]
        if time.time() > end or {"clicked", "told"} & {w for w, _ in rows}: break
        time.sleep(.01)
    time.sleep(.05); rows = [(r["what"], r["control"]) for r in app.rows()[before:]]
    return {"kind": kind, "way": way, "n": n, "wrong": wrong, "rows": rows, **{w: sum(x == (w, name) for x in rows) for w in ("clicked", "changed", "told", "shown")}}

here.put_away(*HOSTED); rounds, all_ = int(sys.argv[1]), []
print("| Control | Way | Tries | Its Click was heard | Its change was heard | A bound field's app was told | More than once | Refused | The person's loss |\n|---|---|---|---|---|---|---|---|---|")
for kind in sys.argv[2:]:
    for i, (way, do) in enumerate(WAYS[kind].items()):
        app = App("wpf", witnessed=True); w = Witness(1 + i)
        try:
            h = u.FindWindowW(None, "Proof wpf"); time.sleep(1.5); w.step(way); rs = [tried(h, app, CONTROLS[kind][n % len(CONTROLS[kind])], way, do, n) for n in range(rounds)]; w.step("nothing"); time.sleep(.5); report = w.end()
        finally: w.p.kill(); app.close()
        heard = lambda what: sum(r[what] > 0 for r in rs); all_ += rs
        lost = collections.Counter(("the front" if "had the front" in l["what"] else l["what"][:60]) for l in report["lost"])
        print(f"| {kind} | {way} | {rounds} | {heard('clicked')} | {heard('changed')} | {heard('told')} | {sum(max(r['clicked'], r['changed'], r['told']) > 1 for r in rs)} | {sum(bool(r['wrong']) for r in rs)} | {dict(lost) or 'none'}, {report['did']['keys']} keys |", flush=True)
        for x, c in collections.Counter(r["wrong"] for r in rs if r["wrong"]).most_common(2): print(f"  {c}x {x}", file=sys.stderr)
        with open("build/ways.jsonl", "a", encoding="utf-8") as f: f.writelines(json.dumps(r) + "\n" for r in rs)
