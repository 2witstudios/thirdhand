"""Puts a window with a name on the desktop and has Windows cloak it. Then runs what is named after it."""
import ctypes, subprocess, sys, time
from ctypes import wintypes as t
import tkinter as k
u, d = ctypes.windll.user32, ctypes.windll.dwmapi; u.GetAncestor.restype = u.FindWindowW.restype = t.HWND
w = k.Tk(); w.title("Kept from the screen"); w.geometry("260x120+900+100"); w.update(); time.sleep(.5); w.update()
h = u.FindWindowW(None, "Kept from the screen"); on = t.BOOL(1); said = d.DwmSetWindowAttribute(t.HWND(h), 13, ctypes.byref(on), 4); w.update()
is_ = t.DWORD(); d.DwmGetWindowAttribute(t.HWND(h), 14, ctypes.byref(is_), 4); print(f"cloaking said {said}, cloaked is {is_.value}, IsWindowVisible {u.IsWindowVisible(t.HWND(h))}", flush=True)
p = subprocess.Popen([sys.executable, *sys.argv[1:]])
while p.poll() is None: w.update(); time.sleep(.02)
w.destroy(); print(f"it ended with {p.returncode}", flush=True)
