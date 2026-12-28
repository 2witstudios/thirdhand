"""What a bound Windows Forms field's app saves after our own hands typed in it, by the button, the menu and Ctrl+S, each 8 times, in the same call and in the next. Someone types in front."""
import collections, ctypes, os, pathlib, sys, threading, time
from ctypes import wintypes as t
os.environ["PROOF_WINDOW"] = "ways"; sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent / "rivals")]
from run import HOSTED, App, Witness, here
from routes import TOOLS
u = ctypes.WinDLL("user32"); u.GetForegroundWindow.restype = t.HWND; u.SetProcessDPIAware()
def pid(h): p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); return p.value
def text(f, h): b = ctypes.create_unicode_buffer(80); f(t.HWND(h), b, 80); return b.value
EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
def over(theirs, app):
    """The app's shown windows above theirs: class, name, place, size, style. And who has the front."""
    found = []
    @EACH
    def each(h, _):
        if h == theirs: return False
        if pid(h) == app and u.IsWindowVisible(t.HWND(h)):
            r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r)); found.append((hex(h), text(u.GetClassNameW, h)[:40], text(u.GetWindowTextW, h), (r.left, r.top, r.right - r.left, r.bottom - r.top), hex(u.GetWindowLongW(t.HWND(h), -20) & 0xffffffff)))
        return True
    u.EnumWindows(each, 0); return pid(u.GetForegroundWindow() or 0) == pid(theirs), tuple(found)
here.put_away(*HOSTED); app, tool = App("winforms", witnessed=True), TOOLS["thirdhand-new"](); w = Witness(1); got, said, n = collections.defaultdict(collections.Counter), {}, 0
SAVES = {"the button": ("click", "Save"), "the menu": ("menu", "File > Save all"), "Ctrl+S": ("press", "ctrl+s")}
began = time.time(); own, on, seen = int(app.id), True, []
def look():
    """Only what lasts is said: a state that stood for half a second."""
    global theirs
    last, since, told = None, 0, None
    while on:
        now = over(theirs, own)
        if now != last: last, since = now, time.time()
        elif now != told and time.time() - since > .5: told = now; print(f"    {since - began:.2f} s: theirs in front: {now[0]}; over it: {now[1] or 'nothing'}", flush=True)
        time.sleep(.002)
try:
    time.sleep(1.5); theirs = u.GetForegroundWindow(); print("theirs:", text(u.GetClassNameW, theirs), text(u.GetWindowTextW, theirs), hex(u.GetWindowLongW(t.HWND(theirs), -20) & 0xffffffff)); eyes = threading.Thread(target=look, daemon=True); eyes.start()
    for _ in range(8):
        for how, step in SAVES.items():
            for apart in (False, True):
                n += 1; city, before = f"Porto {n}", len(app.rows()); w.step(how)
                if apart: answer = tool.once(app, ("type", "City", city)) + "\n--\n" + tool.once(app, step)
                else: answer = tool.once(app, ("type", "City", city), step)
                end = time.time() + 1
                while not (rows := [r["value"] for r in app.rows()[before:] if r["what"] == "saved"]) and time.time() < end: time.sleep(.02)
                got[how, "in the next call" if apart else "in the same call"]["nothing was saved" if not rows else "the new text" if rows[-1] == city else "an old text"] += 1; said.setdefault((how, apart), answer); print(f"{time.time() - began:.0f} s {how}, apart {apart}: saved {rows[-1:]}, wanted {city}", flush=True)
    w.step("nothing"); time.sleep(.5); report = w.end()
finally: on = False; print(f"it began at {began:.2f}; trace:", *[l for l in tool.trace() if "ront" in l][:150], sep="\n  "); w.p.kill(); tool.close(); app.close()
print("| Saved by | | What was saved |\n|---|---|---|"); [print(f"| {how} | {when} | {dict(c)} |") for (how, when), c in got.items()]
print("lost of the person's:", collections.Counter(l["what"][:70] for l in report["lost"]).most_common(4) or "nothing", "of", report["did"]["keys"], "keys")
for (how, apart), a in said.items(): print(f"=== {how}, {'next call' if apart else 'same call'}\n{a[:700]}")
