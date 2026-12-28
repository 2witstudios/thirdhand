"""Throwaway: which call on a page's control brings its window forward or takes the person's keys, while they are in another window of that Chrome."""
import ctypes, ctypes.wintypes, json, pathlib, subprocess, sys, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import comtypes, comtypes.client
comtypes.client.GetModule("UIAutomationCore.dll"); from comtypes.gen import UIAutomationClient as U
import here, clicks
from web import Web
u = ctypes.windll.user32; who, part = sys.argv[1:3]; N = 12
uia = comtypes.CoCreateInstance(comtypes.GUID("{e22ad333-b25f-460c-83d0-0581107395c9}"), interface=U.IUIAutomation2, clsctx=comtypes.CLSCTX_INPROC_SERVER); uia.AutoSetFocus = 0
def pattern(e, id, kind):
    p = e.GetCurrentPattern(id); return p.QueryInterface(kind) if p else None
legacy = lambda e: pattern(e, U.UIA_LegacyIAccessiblePatternId, U.IUIAutomationLegacyIAccessiblePattern)
def named(root, name, kind=None, many=False):
    c = uia.CreatePropertyCondition(U.UIA_NamePropertyId, name)
    if kind: c = uia.CreateAndCondition(c, uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, kind))
    end = time.time() + 1.5
    while not (e := root.FindFirst(U.TreeScope_Descendants, c)) and time.time() < end: time.sleep(.02)
    if not e: raise LookupError(name)
    return e
class Types(clicks.Beside):
    """Clicks once, and then types five keys a second, with a rest after each ten: letters, or Return and Space in turn."""
    keys = (0x45,)
    def go(self):
        clicks.click(600, 520); self.clicks = 1; time.sleep(1)
        while self.on:
            for i in range(10):
                if not self.on: return
                k = self.keys[i % len(self.keys)]; u.keybd_event(k, 0, 0, 0); u.keybd_event(k, 0, 2, 0); self.clicks += 1; time.sleep(.2)
            time.sleep(1.5)
class Returns(Types): keys = (0x0D, 0x20)
PEOPLE = {"types": Types, "returns": Returns, "clicks": clicks.Beside}
def focus(e): legacy(e).Select(1)
def setfocus(e): e.SetFocus()
def value(e, t): pattern(e, U.UIA_ValuePatternId, U.IUIAutomationValuePattern).SetValue(t)
def invoke(e): pattern(e, U.UIA_InvokePatternId, U.IUIAutomationInvokePattern).Invoke()
def toggle(e): pattern(e, U.UIA_TogglePatternId, U.IUIAutomationTogglePattern).Toggle()
def pick(e): pattern(e, U.UIA_SelectionItemPatternId, U.IUIAutomationSelectionItemPattern).Select()
def expand(e): pattern(e, U.UIA_ExpandCollapsePatternId, U.IUIAutomationExpandCollapsePattern).Expand()
OPTIONS = ("Utilities", "Games", "Developer Tools")
def select(first, choose):
    def go(root, w, n):
        s = named(root, "Category", U.UIA_ComboBoxControlTypeId); want = next(o for o in OPTIONS[n % 3:] + OPTIONS if o != w.state["category"])
        for f in first: f(s)
        choose(named(root if first else s, want, U.UIA_ListItemControlTypeId)); return lambda: w.state["category"] == want
    return go
def raw(choose):
    """The options of a list that is closed, if the page shows them at all."""
    def go(root, w, n):
        s = named(root, "Category", U.UIA_ComboBoxControlTypeId); want = next(o for o in OPTIONS[n % 3:] + OPTIONS if o != w.state["category"]); walk = uia.RawViewWalker
        def all(e, deep=0):
            k = walk.GetFirstChildElement(e)
            while k: yield k; yield from (all(k, deep + 1) if deep < 4 else ()); k = walk.GetNextSiblingElement(k)
        o = next((k for k in all(s) if k.CurrentName == want), None)
        if not o: raise LookupError(f"closed, it shows {[(k.CurrentControlType, k.CurrentName) for k in all(s)]}")
        choose(o); return lambda: w.state["category"] == want
    return go
def field(name, key, first=()):
    def go(root, w, n):
        e = named(root, name, U.UIA_EditControlTypeId)
        for f in first: f(e)
        value(e, f"text {n}"); return lambda: w.state[key].strip() == f"text {n}"
    return go
def only(f, name, kind, right=lambda w: True):
    def go(root, w, n): f(named(root, name, kind)); return lambda: right(w)
    return go
def button(root, w, n): was = w.state["submitted"]; invoke(named(root, "Add for Review", U.UIA_ButtonControlTypeId)); return lambda: w.state["submitted"] == was + 1
def box(root, w, n): was = w.state["phased"]; toggle(named(root, "Phased release", U.UIA_CheckBoxControlTypeId)); return lambda: w.state["phased"] != was
def radio(root, w, n): want = ("auto", "manual")[n % 2]; pick(named(root, ("Release automatically", "Release manually")[n % 2], U.UIA_RadioButtonControlTypeId)); return lambda: w.state["when"] == want
def track(first):
    def go(root, w, n):
        t = named(root, "Track", U.UIA_ComboBoxControlTypeId); want = ("Beta", "Stable")[n % 2]
        for f in first: f(t)
        o = named(root, want, U.UIA_ListItemControlTypeId); pick(o); return lambda: w.state["track"] == want
    return go
def state(e): return pattern(e, U.UIA_ExpandCollapsePatternId, U.IUIAutomationExpandCollapsePattern).CurrentExpandCollapseState
def collapse(e): pattern(e, U.UIA_ExpandCollapsePatternId, U.IUIAutomationExpandCollapsePattern).Collapse()
TRACE = []
def tidy(first, shut, option=None):
    """Opens the list, chooses at once, and closes the list again if wanted. Notes what the list did, in ms after it was asked to open."""
    def go(root, w, n):
        s = named(root, "Category", U.UIA_ComboBoxControlTypeId); want = next(o for o in OPTIONS[n % 3:] + OPTIONS if o != w.state["category"]); note = [("before", state(s))]
        c = uia.CreateAndCondition(uia.CreatePropertyCondition(U.UIA_NamePropertyId, want), uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_ListItemControlTypeId))
        for f in first: f(s)
        began = time.time(); expand(s); o = None; last = None
        while not o and time.time() < began + 1:
            now = state(s)
            if now != last: note.append((round((time.time() - began) * 1000), now)); last = now
            o = s.FindFirst(U.TreeScope_Descendants, c) or root.FindFirst(U.TreeScope_Descendants, c)
        TRACE.append(note)
        if not o: raise LookupError("no option came")
        note.append((round((time.time() - began) * 1000), "option")); pick(o); note.append((round((time.time() - began) * 1000), "picked"))
        end = time.time() + .5
        while w.state["category"] != want and time.time() < end: time.sleep(.005)
        if shut and state(s) == 1: collapse(s)
        end = time.time() + .5
        while state(s) == 1 and time.time() < end: time.sleep(.005)
        note.append((round((time.time() - began) * 1000), "at the end", state(s))); return lambda: w.state["category"] == want
    return go
def back(name, kind, by):
    """The focus given, and at once given back to the page they are in."""
    def go(root, w, n):
        e = named(root, name, kind); theirs = uia.ElementFromHandle(PERSON[0].window); d = theirs.FindFirst(U.TreeScope_Descendants, uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_DocumentControlTypeId))
        at = time.time(); focus(e); end = time.time() + .5
        while not e.CurrentHasKeyboardFocus and time.time() < end: time.sleep(.001)
        mid = time.time(); by(d); end = time.time() + .5
        while not d.CurrentHasKeyboardFocus and time.time() < end: time.sleep(.001)
        TRACE.append([round((mid - at) * 1000), round((time.time() - mid) * 1000), bool(d.CurrentHasKeyboardFocus)]); return lambda: True
    return go
PERSON = [None]
def key(k, up=None):
    if up is None: u.keybd_event(k, 0, 0, 0); u.keybd_event(k, 0, 2, 0)
    else: u.keybd_event(k, 0, 2 if up else 0, 0)
def by_click(b): clicks.click(600, 520)
def by_title(b): r = ctypes.wintypes.RECT(); u.GetWindowRect(ctypes.c_void_p(b.window), ctypes.byref(r)); clicks.click(r.left + 330, r.top + 14)
def by_alt_tab(b): key(0x12, False); key(0x09); time.sleep(.4); key(0x12, True)
class Mine(clicks.Beside):
    def go(self): pass
def their_field(b): return named(uia.ElementFromHandle(b.window), "Mine", U.UIA_EditControlTypeId)

def who_is(b, agents, over): return {b.window: "theirs", agents: "the agent's", over.window: "other app"}.get(u.GetForegroundWindow(), "none of them")
def raised(h, on): u.SetWindowPos(ctypes.c_void_p(h), ctypes.c_void_p(-1 if on else -2), 0, 0, 0, 0, 0x13)
def to_other(b, over): raised(b.window, False); raised(over.window, True); over.front(); time.sleep(.3); raised(over.window, False)
def leaks(w): return sum(w.state.get("leaked", {}).values())
def back(b): focus(their_field(b)); time.sleep(.05)
def middle(e): r = e.CurrentBoundingRectangle; return (r.left + r.right) // 2, (r.top + r.bottom) // 2
def bar(): return uia.ElementFromHandle(u.FindWindowW("Shell_TrayWnd", None))
def button():
    all = bar().FindAll(U.TreeScope_Descendants, uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_ButtonControlTypeId))
    return next(all.GetElement(i) for i in range(all.Length) if "Chrome" in (all.GetElement(i).CurrentName or ""))
def ctrl_click(b): x, y = middle(button()); key(0x11, False); clicks.click(x, y); key(0x11, True)
def plain_click(b): clicks.click(*middle(button())); time.sleep(.8)
CALLS = {"nothing": lambda e, b: None, "focus": lambda e, b: focus(e), "focus and back": lambda e, b: (focus(e), time.sleep(.05), back(b))}

# The focus is given while another app is in front, and a value with it, as a step does. They come to their own window of that Chrome later, and type.
def letters(b, n=10):
    for _ in range(n): key(0x45); time.sleep(.08)
w = Web(); over = clicks.Person(); total = {}
try:
    with Mine(w) as b:
        agents = next(h for h in b.windows() if h != b.window); root = uia.ElementFromHandle(agents); fields = [named(root, n, U.UIA_EditControlTypeId) for n in ("Version", "What's new")]; mine = their_field(b)
        for how, comes in {"a click": by_click, "Alt+Tab": by_alt_tab}.items():
            for call in ("focus", "nothing"):
                for after in (.5, 2, 5):
                    rows = []
                    for n in range(8 if call == "focus" else 3):
                        clicks.click(600, 520); time.sleep(.2); to_other(b, over); raised(b.window, how == "a click"); time.sleep(.1); value(mine, ""); had = leaks(w); start = who_is(b, agents, over); e = fields[n % 2]
                        if call == "focus": focus(e); value(e, f"text {n}")
                        time.sleep(after); still = who_is(b, agents, over); has = bool(e.CurrentHasKeyboardFocus); comes(b); time.sleep(.02); came = who_is(b, agents, over); letters(b); time.sleep(.4)
                        rows.append((start, still, came, has, len(pattern(mine, U.UIA_ValuePatternId, U.IUIAutomationValuePattern).CurrentValue), leaks(w) - had, e.CurrentValue if hasattr(e, "CurrentValue") else ""))
                    counted = [r for r in rows if r[0] == r[1] == "other app" and r[2] == "theirs"]
                    print(f"LATER {how} | {call} | {after} s | rounds {len(rows)}, counted {len(counted)}, field had the focus {sum(r[3] for r in counted)}, keys of 10 in the agent's page {[r[5] for r in counted]}, in their own {[r[4] for r in counted]} | not counted {[r[:6] for r in rows if r not in counted]}", flush=True)
        b.on = False
finally: over.p.kill(); w.close()
