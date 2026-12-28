"""Three windows in an order that no step may change: the person's, the agent's right under it, and another of the person's under that. Giving the front back
to the one they were in isn't enough: with only one window of theirs nobody sees that the agent's stays over the other. The one below is made here."""
import ctypes, subprocess, sys, time
from ctypes import wintypes as t
u = ctypes.WinDLL("user32"); u.FindWindowW.restype = u.GetForegroundWindow.restype = t.HWND; EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
BELOW = "import tkinter as k; w = k.Tk(); w.title('Else'); w.geometry('260x120+680+330'); w.mainloop()"

class Three:
    def __init__(self, agents):
        """Takes the agent's window, and the front once, for the one below: before the person begins."""
        self.p = subprocess.Popen([sys.executable, "-c", BELOW]); end = time.time() + 20
        while not (below := u.FindWindowW(None, "Else")) and time.time() < end: time.sleep(.1)
        time.sleep(.5); self.agents, self.below, self.names = agents, below, {}
    def lay(self, theirs):
        """In their order, without giving any the front. Says so if that didn't work: then nothing is shown."""
        self.names = {theirs: "theirs", self.agents: "the agent's", self.below: "their other"}; above = 0
        if None in self.names or len(self.names) != 3: return f"not every window is there: {self.names}"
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
        r = t.RECT(); u.GetWindowRect(t.HWND(self.below), ctypes.byref(r)); u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
    def close(self): self.p.kill()
