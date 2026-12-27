"""thirdhand takes the right to come forward from the agent's app, with a mouse move by nothing. After that, and also when it is
ended in the middle of it, what the person does brings windows forward as ever: a click, Alt+Tab, and a program they start, whose
window is up a second later. Used by beside.py; takes the front and the keyboard."""
import ctypes, subprocess, sys, threading, time
from ctypes import wintypes as t
import here
u = ctypes.WinDLL("user32"); u.GetForegroundWindow.restype = t.HWND
# A window. The key S starts another program with a window of its own a second later, D opens a dialog of its own then.
WINDOW = '''
import subprocess, sys, tkinter as tk
r = tk.Tk(); r.title(sys.argv[1]); r.geometry("300x200+" + sys.argv[2])
r.bind("s", lambda e: r.after(1000, lambda: subprocess.Popen([sys.executable, "-c", sys.argv[3], "Started", "500+300", ""])))
def dialog(): d = tk.Toplevel(r); d.title("Dialog"); d.geometry("200x100+350+350"); d.focus_set()
r.bind("d", lambda e: r.after(1000, dialog)); r.after(60000, r.destroy); r.mainloop()
'''
def title():
    b = ctypes.create_unicode_buffer(200); u.GetWindowTextW(t.HWND(u.GetForegroundWindow()), b, 200); return b.value
def comes(name, seconds=6):
    end = time.time() + seconds
    while time.time() < end:
        if title() == name: time.sleep(.5); return title() == name
        time.sleep(.01)
    return False
class Last(ctypes.Structure): _fields_ = [("size", t.UINT), ("at", t.DWORD)]
def last(): l = Last(8, 0); u.GetLastInputInfo(ctypes.byref(l)); return l.at
def key(k): u.keybd_event(k, 0, 0, 0); u.keybd_event(k, 0, 2, 0)
def alt_tab():
    before = title(); u.keybd_event(0x12, 0, 0, 0); key(9); time.sleep(.3); u.keybd_event(0x12, 0, 2, 0); end = time.time() + 3
    while time.time() < end and title() in (before, "", "Task Switching"): time.sleep(.01)
    now = title(); time.sleep(.5); return now not in (before, "", "Task Switching") and title() == now
def checks(bring, act, ending, again, click):
    """`bring` clicks in Chrome, `act` does something in it, `ending` gives what ends thirdhand, `again` starts it anew."""
    bad = []; one = subprocess.Popen([sys.executable, "-c", WINDOW, "Theirs", "20+20", WINDOW])
    def place(name):
        h = u.FindWindowW(None, name); r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r)); return h, r
    def theirs():
        for _ in range(3):
            h, r = place("Theirs"); u.SetWindowPos(t.HWND(h), None, 0, 0, 0, 0, 0x13); click(r.left + 100, r.top + 120)
            if comes("Theirs", 2): return True
        return False
    try:
        if not comes("Theirs", 10) and not theirs(): return ["their window didn't open"]
        for ended in (False, True):
            for what in ("a click", "Alt+Tab", "a program they start", "a dialog of theirs"):
                bring(); time.sleep(.3); h, r = place("Theirs")
                # It comes forward with nobody touching anything, as the console did.
                me, them = ctypes.windll.kernel32.GetCurrentThreadId(), u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow()), None)
                u.AttachThreadInput(me, them, 1); u.SetForegroundWindow(t.HWND(h)); u.AttachThreadInput(me, them, 0); came = comes("Theirs", 2)
                before = last()
                if ended:
                    end = ending(); until = time.time() + 5; threading.Thread(target=act, daemon=True).start()
                    while time.time() < until and last() == before: pass
                    sent = last() != before; end(); time.sleep(.2)
                else: act(); sent = last() != before
                if what == "a click": theirs(); ok = title() == "Theirs"
                elif what == "Alt+Tab": ok = alt_tab()
                else:
                    ok = theirs()
                    if ok: key(ord("S") if "program" in what else ord("D")); act() if not ended else None; ok = comes("Started" if "program" in what else "Dialog")
                    for name in ("Started", "Dialog"): h, _ = place(name); h and u.PostMessageW(t.HWND(h), 0x10, 0, 0)
                name = f"after the zero move{', thirdhand ended in the middle' if ended else ''}: {what}"
                print("ok  " if ok and sent and came else "FAIL", f"{name}{'' if ok else ': in front is ' + title()}{'' if sent else '; no move was sent'}{'' if came else '; the scene failed'}", flush=True)
                if not (ok and sent and came): bad.append(name); here.keep(name)
                if ended: again()
    finally: one.kill()
    return bad
