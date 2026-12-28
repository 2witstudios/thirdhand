"""Throwaway: what UI Automation says of an empty field, text box and rich text box, before anything is written."""
import ctypes, pathlib, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import comtypes, comtypes.client
comtypes.client.GetModule("UIAutomationCore.dll"); from comtypes.gen import UIAutomationClient as U
from web import Web
uia = comtypes.CoCreateInstance(comtypes.GUID("{e22ad333-b25f-460c-83d0-0581107395c9}"), interface=U.IUIAutomation2, clsctx=comtypes.CLSCTX_INPROC_SERVER); uia.AutoSetFocus = 0
import clicks
def windows(pid):
    found = []; n = ctypes.create_unicode_buffer(80); p = clicks.t.DWORD(); T = clicks.t
    def each(h, _):
        clicks.u.GetWindowThreadProcessId(T.HWND(h), ctypes.byref(p)); clicks.u.GetClassNameW(T.HWND(h), n, 80)
        if p.value == pid and n.value == "Chrome_WidgetWin_1" and clicks.u.IsWindowVisible(T.HWND(h)): found.append(h)
        return True
    clicks.u.EnumWindows(clicks.EACH(each), 0); return found
KINDS = ["input", "area", "required input", "required area", "bad email", "called invalid", "rich", "richrole", "rich single", "rich search", "rich valid", "rich invalid", "richp"]
names = {v: k for k, v in vars(U).items() if k.startswith("UIA_") and k.endswith("PropertyId") and isinstance(v, int)}
texts = {v: k for k, v in vars(U).items() if k.startswith("UIA_") and k.endswith("AttributeId") and isinstance(v, int)}
w = Web()
try:
    time.sleep(1); root = uia.ElementFromHandle(windows(w.pid)[0]); said = {}
    for kind in KINDS:
        end = time.time() + 5
        while not (e := root.FindFirst(U.TreeScope_Descendants, uia.CreatePropertyCondition(U.UIA_NamePropertyId, "probe " + kind))) and time.time() < end: time.sleep(.05)
        if not e: print("NONE", kind, flush=True); continue
        d = {}
        for id, name in names.items():
            try: d[name] = str(e.GetCurrentPropertyValue(id))[:400]
            except Exception as x: d[name] = "error"
        kids = e.FindAll(U.TreeScope_Children, uia.CreateTrueCondition()); d["kids"] = str(kids.Length)
        p = e.GetCurrentPattern(U.UIA_TextPatternId)
        if p:
            r = p.QueryInterface(U.IUIAutomationTextPattern).DocumentRange; d["range text"] = repr(r.GetText(20))
            enc = r.GetEnclosingElement(); d["enclosing"] = str(enc.CurrentName) + "/" + str(uia.CompareElements(enc, e))
            for id, name in texts.items():
                try: d["text " + name] = str(r.GetAttributeValue(id))[:400]
                except Exception: d["text " + name] = "error"
        said[kind] = d
    for kind, d in said.items(): print("ARIA", kind, d.get("UIA_IsDataValidForFormPropertyId"), d.get("UIA_IsRequiredForFormPropertyId"), d.get("UIA_AriaRolePropertyId"), d.get("UIA_AriaPropertiesPropertyId"), flush=True)
    for key in sorted({k for d in said.values() for k in d}):
        row = {k: d.get(key) for k, d in said.items()}
        if len(set(row.values())) > 1: print("DIFF", key, row, flush=True)
finally: w.close()
