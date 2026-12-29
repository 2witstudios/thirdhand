"""F2, Delete and the row's menu in a window for files, with the cursor really on a row, at Full where nobody is asked. What counts is
what is on the disk. A round in which the cursor wasn't on a row measures nothing and is red. usage: rowkeys.py open|save"""
import os, pathlib, shutil, subprocess, sys, time
import comtypes, comtypes.client
from here import BUILT
from mcp import start, stop
from web.files import folder
if "CI" not in os.environ: sys.exit("this throws files away and takes the front. Run it in CI")
comtypes.client.GetModule("UIAutomationCore.dll"); from comtypes.gen import UIAutomationClient as U
uia = comtypes.CoCreateInstance(comtypes.GUID("{ff48dba4-60ef-4201-aa87-54103eef594e}"), interface=U.IUIAutomation, clsctx=1)
how, ruled = sys.argv[1], "TRIAL_NORULE" not in os.environ; bad, uncounted, changed = [], [], []
START = {"alpha.txt": "a", "bravo.txt": "b", "inner": "folder", "inner\\charlie.txt": "c"}
def disk(at): return {str(p.relative_to(at)): p.read_text() if p.is_file() else "folder" for p in sorted(at.rglob("*"))}
subprocess.run(["reg", "add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "/v", "HideFileExt", "/t", "REG_DWORD", "/d", "0", "/f"], check=True, capture_output=True)
def cursor(pid):
    """What has the cursor in that app: its name, class and whether it is a row."""
    try:
        e = uia.GetFocusedElement()
        return e.CurrentName, e.CurrentClassName, e.CurrentControlType == U.UIA_ListItemControlTypeId and e.CurrentProcessId == pid
    except comtypes.COMError as x: return f"gone {x.hresult}", "", False
def row(pid, name):
    top = uia.ElementFromHandle(dialog(pid)); all = uia.CreateAndCondition(uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_ListItemControlTypeId), uia.CreatePropertyCondition(U.UIA_NamePropertyId, name))
    return top.FindFirst(U.TreeScope_Descendants, all)
def dialog(pid):
    import ctypes; found = []
    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    def each(h, _):
        p = ctypes.c_ulong(); u = ctypes.windll.user32; u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)); b = ctypes.create_unicode_buffer(64); u.GetClassNameW(ctypes.c_void_p(h), b, 64)
        if p.value == pid and b.value == "#32770" and u.IsWindowVisible(ctypes.c_void_p(h)): found.append(h)
        return True
    ctypes.windll.user32.EnumWindows(each, None)
    if not found: raise LookupError("no window for files")
    return found[0]
c = start(full=True); print(f"{how}, {'WITH THE RULE' if ruled else 'without the rule'}", flush=True)
# Three ways onto a row. Two are an agent's own.
def by_folder(do, pid): do("open", "inner"); time.sleep(1); do("press", "down"); return "charlie.txt"
def by_tab(do, pid):
    do("click", "alpha.txt")
    for _ in range(14):
        if cursor(pid)[2]: break
        do("press", "shift+tab")
    # The list has the cursor then, and the arrow puts it on a row.
    do("press", "down"); do("press", "up"); return cursor(pid)[0]
def by_test(do, pid):
    do("click", "alpha.txt"); e = row(pid, "alpha.txt"); e.SetFocus(); time.sleep(.4); return "alpha.txt"
def menu(do, item):
    do("press", "shift+f10"); time.sleep(.6); print("       menu:", " | ".join(l.strip() for l in c.look(PID)[1].splitlines() if "menuitem" in l)[:700], flush=True); do("click", item)
def name(do): do("press", "z"); do("press", "return")
DEEDS = {"F2, z, Return": lambda do: (do("press", "f2"), name(do)), "Delete": lambda do: do("press", "delete"), "Shift+F10, Rename, z, Return": lambda do: (menu(do, "Rename"), name(do)),
         "Shift+F10, Delete": lambda do: menu(do, "Delete"), "Ctrl+C, Ctrl+V": lambda do: (do("press", "ctrl+c"), do("press", "ctrl+v"))}
for way in (by_folder, by_tab, by_test):
    for deed, does in DEEDS.items():
        what = f"{way.__name__}: {deed}"; at = folder().resolve(); (at / "inner").mkdir(); said = []
        for f, holds in START.items():
            if holds != "folder": (at / f).write_text(holds)
        p = subprocess.Popen([BUILT / "Filebox.exe", how, str(at)], stdout=subprocess.PIPE, text=True); PID = str(p.pid)
        def do(*step):
            ok, out, ms = c.act(PID, step); said.append(f"{step}: {'done' if ok else 'NOT DONE'} {ms} ms: {' '.join(out.split())[:300]}")
        try:
            end = time.time() + 20
            while "alpha" not in c.look(PID)[1]:
                if time.time() > end: raise LookupError("the window never told its files")
                time.sleep(.2)
            way(do, p.pid); time.sleep(.3); on = cursor(p.pid)
            if not on[2]: uncounted.append(what); print(f"NOT COUNTED {what}: the cursor is on {on}", *said, sep="\n       ", flush=True); continue
            was = disk(at); does(do); time.sleep(1); now = disk(at)
            if now != was: changed.append(what)
            print(f"{'CHANGED' if now != was else 'as it was'} {what}: the cursor was on {on[0]!r}, then on {cursor(p.pid)}; on the disk {now if now != was else 'nothing new'}", *said, sep="\n       ", flush=True)
        except Exception as e: bad.append(what); print(f"FAIL {what}: the test itself: {type(e).__name__} {e}", *said, sep="\n       ", flush=True)
        finally: p.kill(); p.wait(); shutil.rmtree(at, ignore_errors=True)
c.close(); stop()
print(f"{how}, {'WITH THE RULE' if ruled else 'without the rule'}: {len(changed)} of {len(DEEDS) * 3} changed the disk: {changed}; {len(uncounted)} not counted: {uncounted}; {len(bad)} failed in the test: {bad}")
sys.exit(bool(bad or uncounted or ruled and changed))
