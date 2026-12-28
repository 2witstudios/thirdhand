"""Which windows lie over the person's before, during and after one step that borrows the front, as Ctrl+S does in a Windows Forms app. A step that borrows
nothing stands beside it. The person has a window of their own, typed in it and then paused. Hosted machines only."""
import collections, ctypes, json, os, pathlib, subprocess, sys, threading, time
from ctypes import wintypes as t
os.environ["PROOF_WINDOW"] = "ways"; sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent / "rivals")]
from run import HOSTED, App, here
from routes import TOOLS
u, dwm = ctypes.WinDLL("user32"), ctypes.WinDLL("dwmapi"); u.FindWindowW.restype = u.GetForegroundWindow.restype = u.GetWindow.restype = t.HWND; u.SetProcessDPIAware()
THEIRS = "import tkinter as k; w = k.Tk(); w.title('Else'); w.geometry('420x320+240+200'); e = k.Text(w); e.pack(); e.focus(); w.mainloop()"
def name(h): b = ctypes.create_unicode_buffer(60); u.GetWindowTextW(t.HWND(h), b, 60); return b.value
def pid(h): p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); return p.value
EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
def state(theirs, app):
    """What is in front, and the app's windows that lie over theirs: name, and whether it is kept on top of all."""
    over, passed = [], False
    @EACH
    def each(h, _):
        nonlocal passed
        if h == theirs: passed = True; return False
        if pid(h) == app and u.IsWindowVisible(t.HWND(h)):
            r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r))
            if r.right - r.left > 2 and r.bottom - r.top > 2: over.append((name(h) or "no name", bool(u.GetWindowLongW(t.HWND(h), -20) & 8)))
        return True
    u.EnumWindows(each, 0); return name(u.GetForegroundWindow() or 0) or "nobody", tuple(over)
def key(k): u.keybd_event(k, u.MapVirtualKeyW(k, 0), 0, 0); time.sleep(.03); u.keybd_event(k, u.MapVirtualKeyW(k, 0), 2, 0); time.sleep(.05)

here.put_away(*HOSTED); other = subprocess.Popen([sys.executable, "-c", THEIRS]); time.sleep(2.5); theirs = u.FindWindowW(None, "Else"); tool = TOOLS["thirdhand-new"](); table = collections.Counter()
STEPS = {"type Name": ("type", "Name", "Ada"), "press Ctrl+S": ("press", "ctrl+s"), "bring it to the front": ("front",)}
try:
    for what, step in STEPS.items():
        app = App("winforms", witnessed=True); own = int(app.id)  # each kind has an app that nothing was done to
        try:
            for n in range(8):
                r = t.RECT(); u.GetWindowRect(t.HWND(theirs), ctypes.byref(r)); u.SetCursorPos(r.left + 200, r.top + 150); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3); [key(65 + k) for k in range(3)]; time.sleep(1.6)
                before, seen, on, began = state(theirs, own), [], True, time.perf_counter()
                def look():
                    while on:
                        now = state(theirs, own)
                        if not seen or seen[-1][1] != now: seen.append((round((time.perf_counter() - began) * 1000), now))
                        time.sleep(.001)
                eyes = threading.Thread(target=look); eyes.start(); answer = tool.once(app, step); answered = round((time.perf_counter() - began) * 1000); time.sleep(1.5); on = False; eyes.join(); after = state(theirs, own)
                key(68); time.sleep(.2); typed = state(theirs, own)
                table[what, "yes" if before[1] else "no", "yes" if any(s[1] for _, s in seen) else "no", "yes" if after[1] else "no", "yes" if typed[1] else "no", after[0]] += 1
                if n < 2 or after[1] and n < 4: print(f"{what}, try {n}: before {before}; answered after {answered} ms\n  " + "\n  ".join(map(str, seen[:14])) + f"\n  after {after}; once they typed on {typed}\n  {answer.splitlines()[1][:160] if len(answer.splitlines()) > 1 else answer[:160]}\n  trace: {str(tool.trace())[-900:]}", flush=True)
        finally: app.close()
finally: tool.close(); other.kill()
print("\n| Step | The app's window over theirs before | during | 1.5 s after | once they typed on | In front after | Tries |\n" + "|---" * 7 + "|"); [print("| " + " | ".join(k) + f" | {n} |") for k, n in table.items()]
