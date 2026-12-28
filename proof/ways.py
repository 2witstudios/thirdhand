"""Which ways of using a WPF control from behind are heard by its app, and what each costs the person who types in front.

  ways.py ROUNDS KIND...    KIND: check, toggle, radio, tab, row, field
  ways.py ROUNDS beside 0|1   the person types in another window of that same app, and a checkbox is ticked in the first

Each way is tried ROUNDS times on one app. The app's own record decides. Hosted Windows machines only; needs `pip install comtypes`.
"""
import collections, ctypes, json, os, sys, threading, time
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
def focused_first(h, e, n): old(e).Select(1); by_pattern(h, e, n)
def focused_then_leaves(h, e, n): focused_first(h, e, n); old(find(h, "Newsletter")).Select(1)
def focused_then_saves(h, e, n): focused_first(h, e, n); old(find(h, "Bold")).DoDefaultAction()
def find(h, name): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30005, name))
CLICKS = {"the pattern": by_pattern, "the older default action": by_default, "a posted click": by_posted_click, "a click while joined": by_joined_click}
KEYS = {"focus, then Space": by_focus_and_space, "the older focus, then Space": by_old_focus_and_space}
WAYS = {**{x: {**CLICKS, **KEYS} for x in ("check", "toggle", "radio")}, "tab": CLICKS, "row": CLICKS, "field": {"the pattern": by_pattern, "the pattern, then the focus elsewhere": then_leaves, "the older focus, then the pattern": focused_first, "the same, then the older focus elsewhere": focused_then_leaves, "the same, then another control used from behind": focused_then_saves}}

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

def title(h): name = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(h), name, 99); return name.value or f"window {h}"
class Typist(threading.Thread):
    """Types letters only, some eleven a second, so each Space in the record is ours."""
    def __init__(self): super().__init__(daemon=True); self.typed, self.on = [], True
    def run(self):
        while self.on:
            key = 65 + len(self.typed) % 26; self.typed.append(time.time())
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0); time.sleep(.06)
def beside(way, do, rounds):
    """Each try: they click in their window and type for 3.5 s, and after half a second the box is ticked in the other."""
    os.environ["PROOF_BESIDE"] = "1"; app, rs = App("wpf", witnessed=True), []; time.sleep(1.5)
    try:
        h, theirs = u.FindWindowW(None, "Proof wpf"), u.FindWindowW(None, "Theirs"); r = t.RECT(); u.GetWindowRect(t.HWND(theirs), ctypes.byref(r))
        for n in range(rounds):
            u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
            before, had, p, wrong = len(app.rows()), title(u.GetForegroundWindow()), Typist(), ""; p.start(); time.sleep(.5); began = time.time()
            try: do(h, find(h, "Newsletter"), n)
            except Exception as x: wrong = f"{type(x).__name__} {x}"[:120]
            time.sleep(.05); after = title(u.GetForegroundWindow()); time.sleep(began + 3 - time.time()); p.on = False; p.join(); time.sleep(.3)
            rows = app.rows()[before:]; keys = [(x["at"] / 1e6 - began, x["control"], x["value"]) for x in rows if x["what"] == "key to"]
            astray = [round(at, 2) for at, where, key in keys if where == "Ways" and key != "Space"]
            rs.append({"way": way, "n": n, "wrong": wrong, "front": [had, after, title(u.GetForegroundWindow())], "typed": len(p.typed), "arrived": sum(w == "Theirs" and x != "Space" for _, w, x in keys), "soon": sum(a < 1 for a in astray), "later": sum(a >= 1 for a in astray),
                       "astray": astray, "ours": sum(w == "Theirs" and x == "Space" for _, w, x in keys), "clicked": sum(x["what"] == "clicked" for x in rows), "changed": sum(x["what"] == "changed" for x in rows)})
    finally: app.close()
    total, tries = lambda what: sum(r[what] for r in rs), lambda good: sum(map(bool, map(good, rs)))
    print(f"| {way} | {rounds} | {tries(lambda r: r['clicked'])} | {tries(lambda r: r['changed'])} | {total('typed')} | {total('arrived')} | {total('soon')} | {total('later')} | {tries(lambda r: r['astray'])} | {total('ours')} | {tries(lambda r: r['front'][1] != 'Theirs')} | {tries(lambda r: r['front'][2] != 'Theirs')} | {tries(lambda r: r['wrong'])} |", flush=True)
    for x, c in collections.Counter(str(r["front"]) for r in rs).most_common(3): print(f"  {c}x in front before, after, at the end: {x}", file=sys.stderr)
    with open("build/ways.jsonl", "a", encoding="utf-8") as f: f.writelines(json.dumps(r) + "\n" for r in rs)
    return rs

here.put_away(*HOSTED); rounds, all_ = int(sys.argv[1]), []
if sys.argv[2] == "beside":
    print("| Way | Tries | Its Click was heard | Its change was heard | They typed | Arrived | In our window within 1 s | Later | Tries with a key astray | Our Space in theirs | Another window in front right after | At the end | Refused |\n" + "|---" * 13 + "|")
    alone = beside("nothing is done", lambda *_: None, rounds)
    parts = [{"the older focus, then Space": by_old_focus_and_space, "the older focus alone": lambda h, e, n: old(e).Select(1)}, {"Space alone": lambda h, e, n: space(h), "the pattern": by_pattern}]
    for way, do in parts[int(sys.argv[3])].items(): beside(way, do, rounds)
    sys.exit("their keys don't arrive even when nothing is done: this shows nothing" if any(r["typed"] != r["arrived"] for r in alone) else 0)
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
