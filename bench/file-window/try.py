#!/usr/bin/env python3
"""Throwaway. Whether Windows' file window takes a file's full path by message, from behind: into the text field in its box "File name",
and then Open. What the page got is what counts. Only on a hosted Windows machine."""
import ctypes, json, os, pathlib, subprocess, sys, tempfile, time, urllib.error, urllib.request
from ctypes import wintypes as t
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("only on a hosted machine")
u, k = ctypes.windll.user32, ctypes.windll.kernel32
PROC = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
u.SendMessageTimeoutW.argtypes = [t.HWND, t.UINT, t.WPARAM, ctypes.c_void_p, t.UINT, t.UINT, ctypes.POINTER(ctypes.c_size_t)]
u.PostMessageW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM]; u.GetDlgItem.restype = u.GetParent.restype = u.GetForegroundWindow.restype = t.HWND
for f in (u.EnumChildWindows, ): f.argtypes = [t.HWND, PROC, t.LPARAM]
for f in (u.GetParent, u.GetDlgCtrlID, u.IsWindowVisible, u.IsWindow, u.IsWindowEnabled, u.SetForegroundWindow): f.argtypes = [t.HWND]
u.GetDlgItem.argtypes = [t.HWND, ctypes.c_int]; u.GetClassNameW.argtypes = [t.HWND, t.LPWSTR, ctypes.c_int]

def ask(w, message, a=0, b=None):
    """The answer, or None if there was none in time."""
    out = ctypes.c_size_t(); return out.value if u.SendMessageTimeoutW(w, message, a, b, 2, 1500, ctypes.byref(out)) else None
def text(w): b = ctypes.create_unicode_buffer(2048); ask(w, 0x0D, 2048, ctypes.cast(b, ctypes.c_void_p)); return b.value
def kind(w): b = ctypes.create_unicode_buffer(200); u.GetClassNameW(w, b, 200); return b.value
def every(of=None):
    got = []; each = PROC(lambda w, _: got.append(w) or True); u.EnumChildWindows(of, each, 0) if of else u.EnumWindows(each, 0); return got
def windows(): return [w for w in every() if kind(w) == "#32770" and u.IsWindowVisible(w)]
def until(what, seconds=5):
    end = time.time() + seconds
    while not (got := what()):
        if time.time() > end: return None
        time.sleep(.03)
    return got
def chain(w, top):
    out = []
    while w and w != top: out.append(f"{kind(w)}#{u.GetDlgCtrlID(w)}"); w = u.GetParent(w)
    return " in ".join(out)
def front(): w = u.GetForegroundWindow(); return f"{kind(w)} “{text(w)}”" if w else "nobody"

here = pathlib.Path(tempfile.mkdtemp(prefix="made-up-")); real = ctypes.create_unicode_buffer(1024); k.GetLongPathNameW(str(here), real, 1024); long = pathlib.Path(real.value)
(long / "in here").mkdir(); names = {"proof.txt": 3, "zwei Wörter 文.txt": 5, "in here/proof.txt": 7}
for n, size in names.items(): (long / n).write_bytes(b"x" * size)
page = long / "page.html"
page.write_text("""<!doctype html><title>page</title><input type=file id=one hidden><input type=file id=many multiple hidden>
<button id=b-one onclick="got=null;one.click()">One</button><button id=b-many onclick="got=null;many.click()">Many</button>
<script>let got = null; for (const i of [one, many]) i.onchange = () => { got = [...i.files].map(f => [f.name, f.size]); i.value = '' }</script>""", "utf-8")

def call(method, path, body=None):
    q = urllib.request.Request("http://127.0.0.1:9515" + path, json.dumps(body).encode() if body is not None else None, {"Content-Type": "application/json"}, method=method)
    try: return json.load(urllib.request.urlopen(q, timeout=30))["value"]
    except urllib.error.HTTPError as e: raise RuntimeError(e.read().decode()[:400])
driver = subprocess.Popen([str(pathlib.Path(os.environ["CHROMEWEBDRIVER"], "chromedriver.exe")), "--port=9515"], stdout=subprocess.DEVNULL)
person = subprocess.Popen([sys.executable, "-c", "import tkinter as k; r=k.Tk(); r.title(\"The person's\"); r.geometry('300x200+50+50'); r.after(200, r.focus_force); r.mainloop()"])
time.sleep(2); bad = 0
s = "/session/" + call("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "chrome", "goog:chromeOptions": {"args": ["--no-first-run", "--no-default-browser-check"]}}}})["sessionId"]
try:
    call("POST", s + "/url", {"url": page.as_uri()}); theirs = next(w for w in every() if text(w) == "The person's")
    def tried(title, which, said, way, wants):
        global bad
        u.SetForegroundWindow(theirs); time.sleep(.3); before = front(); was = set(windows())
        b = list(call("POST", s + "/element", {"using": "css selector", "value": f"#b-{which}"}).values())[0]; call("POST", f"{s}/element/{b}/click", {})
        dialog = until(lambda: next((w for w in windows() if w not in was), None))
        if not dialog: print("FAIL ", title, "- no file window came"); bad += 1; return
        came = time.time(); edit = until(lambda: next((w for w in every(dialog) if kind(w) == "Edit" and u.IsWindowVisible(w) and "ComboBox" in chain(w, dialog)), None))
        opened, ready = front(), time.time() - came; ok = u.GetDlgItem(dialog, 1)
        print(f"\n== {title}\n  window “{text(dialog)}”; field after {ready * 1000:.0f} ms: {chain(edit, dialog) if edit else 'none'}; Open: {kind(ok)} “{text(ok)}” enabled {bool(u.IsWindowEnabled(ok))}\n  in front before “{before}”, with the window “{opened}”")
        into = edit if way == "field" else u.GetParent(edit); started = time.time()
        if way == "field": ask(into, 0xB1, 0, ctypes.c_void_p(-1)); answer = ask(into, 0xC2, 1, ctypes.cast(ctypes.c_wchar_p(said), ctypes.c_void_p))
        else: answer = ask(into, 0x0C, 0, ctypes.cast(ctypes.c_wchar_p(said), ctypes.c_void_p))
        time.sleep(.2); read = text(edit); print(f"  written into {kind(into)}: answer {answer}, the field then has it whole: {read == said}" + ("" if read == said else f" ({read!r})"))
        u.PostMessageW(ok, 0xF5, 0, 0); gone = until(lambda: not u.IsWindow(dialog) or not u.IsWindowVisible(dialog), 3); took = time.time() - started
        said_no = [(kind(w), text(w), [x for c in every(w) if (x := text(c))]) for w in windows() if w not in was and w != dialog]
        time.sleep(.4); got = call("POST", s + "/execute/sync", {"script": "return got", "args": []}); good = got == wants
        print(f"  Open pressed: {'the window went' if gone else 'the window stays'}, {took * 1000:.0f} ms from writing; the page got {got}; now in front “{front()}”" + (f"; it says {said_no}" if said_no else ""))
        print("ok   " if good else "FAIL ", title); bad += not good
        for _ in range(4):
            left = [w for w in windows() if w not in was]
            if not left: break
            for w in left: u.PostMessageW(w, 0x10, 0, 0)
            time.sleep(.6)
    one = str(long / "proof.txt"); two = str(long / "zwei Wörter 文.txt"); deep = str(long / "in here" / "proof.txt")
    tried("a full path", "one", one, "field", [["proof.txt", 3]])
    tried("a full path in another folder, same name", "one", deep, "field", [["proof.txt", 7]])
    tried("spaces and letters of other scripts", "one", two, "field", [["zwei Wörter 文.txt", 5]])
    tried("with a short folder name", "one", str(here / "proof.txt"), "field", [["proof.txt", 3]])
    tried("two full paths in quotes", "many", f'"{one}" "{two}"', "field", [["proof.txt", 3], ["zwei Wörter 文.txt", 5]])
    tried("two full paths in quotes, two folders", "many", f'"{one}" "{deep}"', "field", [["proof.txt", 3], ["proof.txt", 7]])
    tried("a file that isn't there", "one", str(long / "none.txt"), "field", None)
    tried("a folder", "one", str(long / "in here"), "field", None)
    tried("written to the box instead of its field", "one", one, "box", [["proof.txt", 3]])
    print("\nthe names on the disk are the same:", sorted(str(p.relative_to(long)).replace("\\", "/") for p in long.rglob("*.txt")) == sorted(names))
finally:
    try: call("DELETE", s)
    except Exception: pass
    driver.kill(); person.kill()
print(f"{bad} otherwise than wanted")
