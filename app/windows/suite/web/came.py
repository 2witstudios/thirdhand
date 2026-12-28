
import clicks, ctypes
from ctypes import wintypes as T
U = clicks.u
def kind(h):
    n = ctypes.create_unicode_buffer(80); U.GetClassNameW(T.HWND(h), n, 80); return n.value
def rect(h):
    r = T.RECT(); U.GetWindowRect(T.HWND(h), ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def chrome():
    found = []
    def each(h, _):
        p = T.DWORD(); U.GetWindowThreadProcessId(T.HWND(h), ctypes.byref(p))
        if p.value == w.pid and kind(h) == 'Chrome_WidgetWin_1' and U.IsWindowVisible(T.HWND(h)): found.append(h)
        return True
    U.EnumWindows(clicks.EACH(each), 0); return found
def key(k, up): U.keybd_event(k, 0, 2 if up else 0, 0)
def spots(h):
    l, t, r, b = rect(h); return [(x, y) for y in (t + 8, t + 20, b - 40, (t + b) // 2) for x in range(l + 200, r - 10, 40) if clicks.at(x, y) == h]
def title(h): l, t, r, b = rect(h); return clicks.click(r - 250, t + 20)
def corner(h): l, t, r, b = rect(h); return clicks.click(r - 40, b - 40)
def free(h): s = spots(h); return clicks.click(*s[0]) if s else 'no spot'
def alt_tab(h): key(0x12, 0); key(9, 0); time.sleep(.05); key(9, 1); time.sleep(.4); key(0x12, 1)
def buttons(h):
    import comtypes.client
    comtypes.client.GetModule('UIAutomationCore.dll'); from comtypes.gen import UIAutomationClient as A
    ui = comtypes.client.CreateObject('{ff48dba4-60ef-4201-aa87-54103eef594e}', interface=A.IUIAutomation)
    root = ui.ElementFromHandle(U.FindWindowW('Shell_TrayWnd', None)); all = root.FindAll(4, ui.CreatePropertyCondition(A.UIA_ControlTypePropertyId, A.UIA_ButtonControlTypeId))
    for i in range(all.Length):
        e = all.GetElement(i)
        if 'Chrome' in (e.CurrentName or ''): r = e.CurrentBoundingRectangle; clicks.click((r.left + r.right) // 2, (r.top + r.bottom) // 2); return e.CurrentName
    return [all.GetElement(i).CurrentName for i in range(all.Length)]
for n in range(3):
    for way in (title, corner, free, alt_tab, buttons):
        h = chrome()[0]; before = front_app().split(chr(92))[-1]; f = U.GetForegroundWindow()
        print('CAME chrome', h, 'iconic', U.IsIconic(T.HWND(h)), 'at', rect(h), 'others', chrome()[1:], '| in front', before, kind(f), rect(f), '| free spots', len(spots(h)), flush=True)
        U.SetWindowPos(T.HWND(h), None, 0, 0, 0, 0, 0x13); time.sleep(.1); top = len(spots(h))
        try: hit = way(h)
        except Exception as e: hit = repr(e)
        time.sleep(.5); print('CAME', way.__name__, 'hit', hit, kind(hit) if isinstance(hit, int) else '', '| free after to the top', top, '| came', front_app().endswith(f' {w.pid}'), front_app().split(chr(92))[-1], flush=True)
        minimise(w.pid); time.sleep(.5); U.ShowWindow(T.HWND(h), 4); time.sleep(.5)
