"""Trial. A window for files: a letter is judged for the search field, and while thirdhand looks what has the cursor there, the cursor goes to the
field for a file's new name. No letter may arrive there. The trial's program waits right after that look (TRIAL_PAUSE), so that it comes about."""
import collections, ctypes, os, pathlib, re, shutil, subprocess, sys, threading, time
from ctypes import wintypes as t
import clicks, here
from here import BUILT
from mcp import start, stop
from web.files import folder
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
import comtypes, comtypes.client
comtypes.client.GetModule("UIAutomationCore.dll"); from comtypes.gen import UIAutomationClient as U
uia = comtypes.CoCreateInstance(comtypes.GUID("{ff48dba4-60ef-4201-aa87-54103eef594e}"), interface=U.IUIAutomation, clsctx=1)
subprocess.run(["reg", "add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "/v", "HideFileExt", "/t", "REG_DWORD", "/d", "0", "/f"], check=True, capture_output=True)
u = ctypes.windll.user32; H = t.HWND; os.environ["THIRDHAND_TRACE"] = "1"; os.environ["TRIAL_PAUSE"] = "400"; PAUSED, RENAME = "a pause after the look at the window for files", 28690
def cls(h): b = ctypes.create_unicode_buffer(80); u.GetClassNameW(H(h), b, 80); return b.value
def below(h):
    all_ = []; each = ctypes.WINFUNCTYPE(ctypes.c_bool, t.HWND, t.LPARAM)(lambda w, _: all_.append(w) or True); u.EnumChildWindows(H(h), each, 0); return all_
def text(h): b, n = ctypes.create_unicode_buffer(300), ctypes.c_size_t(); u.SendMessageTimeoutW(H(h), 0x0D, ctypes.c_size_t(300), b, 2, 1000, ctypes.byref(n)); return b.value
def until(so, seconds):
    end = time.time() + seconds
    while not (got := so()) and time.time() < end: time.sleep(.01)
    return got
at = folder().resolve(); [(at / n).write_text("x") for n in ("alpha.txt", "bravo.txt")]; c = start(full=True); person = clicks.Person()
p = subprocess.Popen([BUILT / "Filebox.exe", "open", str(at)], stdout=subprocess.PIPE, text=True); a = str(p.pid); got = collections.Counter()
try:
    if not until(lambda: "alpha" in c.look(a)[1], 20): sys.exit("the window never told its files")
    tops = []; each = ctypes.WINFUNCTYPE(ctypes.c_bool, t.HWND, t.LPARAM)(lambda w, _: tops.append(w) or True); u.EnumWindows(each, 0)
    def pid_of(h): n = t.DWORD(); u.GetWindowThreadProcessId(H(h), ctypes.byref(n)); return n.value
    box = next(h for h in tops if pid_of(h) == p.pid and cls(h) == "#32770" and u.IsWindowVisible(H(h))); view = next(h for h in below(box) if cls(h) == "SHELLDLL_DefView")
    # The field for a new name comes and goes with each renaming, inside the files' own window.
    field = lambda: next((h for h in below(view) if cls(h) == "Edit" and u.IsWindowVisible(H(h))), None)
    traced = lambda what: here.TRACE.read_text("utf8", errors="replace").count(what); person.front()
    # The person puts the cursor on the row and lets Windows give it a new name.
    named = uia.CreateAndCondition(uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_ListItemControlTypeId), uia.CreatePropertyCondition(U.UIA_NamePropertyId, "alpha.txt"))
    line = uia.ElementFromHandle(box).FindFirst(U.TreeScope_Descendants, named)
    for k in range(8):
        seen = c.look(a)[1]; row = re.search(r'\[(e\d+)\] row "alpha[^"]*"', seen); said = c.act(a, ("click", row[1] if row else "alpha.txt")); found = c.act(a, ("click", "Search Box")); was, moved = traced(PAUSED), traced("the cursor has moved since the look"); new = []
        def renames():
            if until(lambda: traced(PAUSED) > was, 8): comtypes.CoInitialize(); line.SetFocus(); u.PostMessageW(H(view), 0x111, ctypes.c_size_t(RENAME), None); new.append(until(field, .35))
        other = threading.Thread(target=renames); other.start(); ok, out, ms = c.act(a, ("press", "z")); other.join(); time.sleep(.2); now = text(new[0]) if new and new[0] else None
        what = "no pause" if not new else "no field for a new name" if not new[0] else "THE LETTER IS IN THE NEW NAME" if now not in ("alpha.txt", "alpha") else "no letter there"; got[what] += 1
        print(f"   {k}: {what}: {now!r}; the check held it back: {traced('the cursor has moved since the look') > moved}; {ms} ms: {' '.join(out.split())[:260]}", flush=True)
        if k < 3: print("      before that:", " ".join(said[1].split())[:200], "|", " ".join(found[1].split())[:300], flush=True)
        if f := field(): u.PostMessageW(H(f), 0x100, ctypes.c_size_t(0x1B), None); until(lambda: not field(), 2)
    print("       on the disk:", sorted(x.name for x in at.iterdir()))
finally: p.kill(); person.p.kill(); c.close(); stop(); shutil.rmtree(at, ignore_errors=True)
print(f"renames: {dict(got)}"); bad = got["THE LETTER IS IN THE NEW NAME"] or got["no letter there"] < 4; sys.exit(bool(bad))
