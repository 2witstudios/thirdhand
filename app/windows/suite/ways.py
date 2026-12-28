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
CALLS = {"focus": lambda e, b: focus(e), "nothing": lambda e, b: None, "focus and back": lambda e, b: (focus(e), time.sleep(.05), focus(their_field(b)), time.sleep(.05))}
for call, does in CALLS.items():
    for how, comes in {"a click in the page": by_click, "a click on the title": by_title, "Alt+Tab": by_alt_tab}.items():
        w = Web(); rows, over = [], clicks.Person()
        try:
            with Mine(w) as b:
                agents = next(h for h in b.windows() if h != b.window); root = uia.ElementFromHandle(agents); e = named(root, "Version", U.UIA_EditControlTypeId); mine = their_field(b); clicks.click(600, 520); time.sleep(.3)
                for n in range(8):
                    # They were in their Chrome window last, and are in another app now.
                    clicks.click(600, 520); time.sleep(.3); u.SetWindowPos(ctypes.c_void_p(b.window), ctypes.c_void_p(-2), 0, 0, 0, 0, 0x13)
                    who = lambda: {b.window: "theirs", agents: "the agent's", over.window: "other app"}.get(u.GetForegroundWindow(), "none of them"); was = who(); u.SetWindowPos(ctypes.c_void_p(over.window), ctypes.c_void_p(-1), 0, 0, 0, 0, 0x13); under = clicks.at(985, 685); under = {b.window: "theirs", agents: "the agent's", over.window: "other app"}.get(under, "none of them"); other = over.front(); time.sleep(.3); u.SetWindowPos(ctypes.c_void_p(over.window), ctypes.c_void_p(-2), 0, 0, 0, 0, 0x13); begun = who(); u.SetWindowPos(ctypes.c_void_p(b.window), ctypes.c_void_p(-1), 0, 0, 0, 0, 0x13)
                    value(mine, ""); leaked = sum(w.state.get("leaked", {}).values()); away = len(b.away)
                    does(e, b); time.sleep(1); still = who()
                    comes(b); time.sleep(.35); front = u.GetForegroundWindow(); whose = "theirs" if front == b.window else "the agent's" if front == agents else "other"
                    for k in (0x45, 0x20, 0x45, 0x0D, 0x45, 0x20): key(k); time.sleep(.08)
                    time.sleep(.5); rows.append((was, under, begun, still, whose, len(pattern(mine, U.UIA_ValuePatternId, U.IUIAutomationValuePattern).CurrentValue), sum(w.state.get("leaked", {}).values()) - leaked))
                b.on = False
            print(f"LATER {call} | then {how} | (in front after a click in theirs, what lay where the other app is clicked, in front before the call, in front after it, in front once they came, keys in their field of 5, keys in the agent's page of 6) {rows}", flush=True)
        except BaseException as x: print("BROKE", call, how, type(x).__name__, str(x)[:500], rows, flush=True)
        finally: over.p.kill(); w.close()
