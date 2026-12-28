"""Four windows in an order that no step may change: the person's, another of theirs, the agent's under both, and a third of theirs under that. Giving the front
back to the one they were in isn't enough: the agent's would stay over the other, and with only one window of theirs nobody sees it. Two are made here."""
import ctypes, subprocess, sys, time
from ctypes import wintypes as t
u = ctypes.WinDLL("user32"); u.FindWindowW.restype = u.GetForegroundWindow.restype = t.HWND; EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
MADE = """import tkinter as k
w = k.Tk(); w.title('Else'); w.geometry('260x120+680+330'); v = k.Toplevel(w); v.title('Third'); v.geometry('260x120+680+500'); w.mainloop()"""

def switch_to(window):
    """As with Alt+Tab: while a step works no app may come forward by itself, and Alt says that this is the person. A click would wait until the app looks at
    what came before it."""
    u.keybd_event(0x12, 0x38, 0, 0); u.SetForegroundWindow(t.HWND(window)); u.keybd_event(0x12, 0x38, 2, 0)

class Order:
    def __init__(self, agents):
        """Takes the agent's window, and the front once, for the two made here: before the person begins."""
        self.p = subprocess.Popen([sys.executable, "-c", MADE]); end = time.time() + 20
        while not all(made := [u.FindWindowW(None, w) for w in ("Else", "Third")]) and time.time() < end: time.sleep(.1)
        time.sleep(.5); self.agents, (self.other, self.third), self.names = agents, made, {}
    def lay(self, theirs):
        """In their order, without giving any the front. Says so if that didn't work: then nothing is shown."""
        self.names = {theirs: "theirs", self.other: "their other", self.agents: "the agent's", self.third: "their third"}; above = 0
        if None in self.names or len(self.names) != 4: return f"not every window is there: {self.names}"
        for h in self.names: u.SetWindowPos(t.HWND(h), t.HWND(above), 0, 0, 0, 0, 0x13); above = h
        time.sleep(.1); return "" if self.now() == [*self.names.values()] else f"the windows couldn't be laid in order, so this shows nothing of it: {self.now()}"
    def now(self):
        found = []
        @EACH
        def each(h, _): h in self.names and found.append(self.names[h]); return True
        u.EnumWindows(each, 0); return found
    def changed(self): return "" if self.now() == [*self.names.values()] else f"the windows lie in another order: {self.now()}"
    def leave(self):
        """The person goes to their other window with a click, which puts it over the rest."""
        r = t.RECT(); u.GetWindowRect(t.HWND(self.other), ctypes.byref(r)); u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
    def close(self): self.p.kill()
