"""Throwaway: which call on a page's control brings its window forward or takes the person's keys, while they are in another window of that Chrome."""
import ctypes, json, pathlib, subprocess, sys, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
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
WAYS = {
 "select": {"open, choose, close": tidy((), True), "open, choose, leave it": tidy((), False), "focus, open, choose, close": tidy((focus,), True)},
 "back": {"focus and back, field": back("Version", U.UIA_EditControlTypeId, focus), "focus and back, rich text box": back("Description", U.UIA_EditControlTypeId, focus), "focus and back by SetFocus": back("Version", U.UIA_EditControlTypeId, setfocus)},
}
for name, way in WAYS[part].items():
    w = Web(); right, away, keys, tooks, said = 0, 0, 0, [], {}
    try:
        with PEOPLE[who](w) as person:
            PERSON[0] = person; TRACE.clear(); theirs = person.window; agents = next(h for h in person.windows() if h != theirs); root = uia.ElementFromHandle(agents); named(root, "Version", U.UIA_EditControlTypeId)
            letters = lambda: dict(w.state.get("leaked", {}))
            for n in range(N):
                before, seen, at, heard = len(person.away), sum(letters().values()), time.time(), dict(w.state.get("heard", {}))
                try: ok = way(root, w, n); end = time.time() + 1.2
                except Exception as e: said[f"{type(e).__name__} {str(e)[:260]}"] = said.get(f"{type(e).__name__} {str(e)[:260]}", 0) + 1; ok = lambda: False; end = 0
                while not (good := ok()) and time.time() < end: time.sleep(.01)
                tooks.append(round((time.time() - at) * 1000)); right += good; time.sleep(1); away += len(person.away) > before; keys += sum(letters().values()) > seen; last = {k: v - heard.get(k, 0) for k, v in w.state.get("heard", {}).items() if v != heard.get(k, 0)}
            print(f"WAY {who} | {name} | right {right} of {N} | their window left the front in {away}, ms {[x[2] for x in person.away]} | their keys in the page after {keys}, in all {letters()} | the page heard at the last {last} | sent off {w.state["submitted"]} | value {w.state['version'][:30]!r} {w.state['notes'][:20]!r} | took {sorted(tooks)[N // 2]} | {said}", flush=True)
            # One more, and then nothing for eight seconds: for how long do their keys go to the page?
            before, at, ends = sum(letters().values()), time.time(), 0
            try: way(root, w, N)
            except Exception: pass
            while time.time() < at + 8:
                if (now := sum(letters().values())) != before: before, ends = now, time.time() - at
                time.sleep(.01)
            print(f"LONG {who} | {name} | the last of their keys came to the page {round(ends, 1)} s after the call, of 8", flush=True)
            print("TRACE", who, name, TRACE, flush=True); person.on = False
    except BaseException as e: print("BROKE", who, name, type(e).__name__, str(e)[:500], flush=True)
    finally: w.close()
