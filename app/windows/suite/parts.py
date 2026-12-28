"""Prints what the system's message boxes are made of."""
import ctypes, sys, threading, time
from ctypes import wintypes as t
u = ctypes.WinDLL("user32"); u.FindWindowW.restype = t.HWND; EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM); u.GetWindowLongW.restype = ctypes.c_long
u.MessageBoxW.argtypes = [t.HWND, t.LPCWSTR, t.LPCWSTR, t.UINT]
def show(box):
    out = []
    @EACH
    def each(h, _):
        c, w = ctypes.create_unicode_buffer(64), ctypes.create_unicode_buffer(2000); u.GetClassNameW(t.HWND(h), c, 64); u.GetWindowTextW(t.HWND(h), w, 2000)
        style = u.GetWindowLongW(t.HWND(h), -16) & 0xFFFFFFFF
        out.append(f"{c.value} number {u.GetDlgCtrlID(t.HWND(h)) & 0xFFFF} style {style:08x} type {style & 0x1f:x} shown {bool(style >> 28 & 1)} {w.value[:30]!r} ({len(w.value)})"); return True
    u.EnumChildWindows(t.HWND(box), each, 0); return out
def look(title, tries=100):
    for _ in range(tries):
        if box := u.FindWindowW("#32770", title): time.sleep(.2); return box
        time.sleep(.05)
def disabled(h): return bool(u.GetWindowLongW(t.HWND(h), -16) & 0x08000000)
for name, kind, text in [(f"icon {i:02x}, buttons {b}", i | b, "Delete these files?") for i, b in [(0, 0), (0x10, 1), (0x20, 2), (0x30, 3), (0x40, 4), (0x30, 5), (0, 6)]] + [("help", 0x4003, "Q"), ("long", 0, "word " * 390), ("no text", 0x30, ""), ("lines", 0x30, "one\n\ntwo & three && four"), ("right to left", 0x100000 | 0x80000, "Q"), ("service style", 0x40000, "Q")]:
    th = threading.Thread(target=lambda: u.MessageBoxW(None, text, "Parts", kind)); th.start(); box = look("Parts")
    print(f"## {name}"); print("\n".join("   " + r for r in show(box)), flush=True)
    for n in (2, 1, 7, 5, 11): u.PostMessageW(t.HWND(box), 0x111, n, None)
    th.join(3)
first = threading.Thread(target=lambda: u.MessageBoxW(None, "one", "First", 4)); first.start(); below = look("First")
second = threading.Thread(target=lambda: u.MessageBoxW(t.HWND(below), "two", "Second", 4)); second.start(); above = look("Second")
print(f"## two: the lower one disabled {disabled(below)}, the upper one {disabled(above)}")
u.PostMessageW(t.HWND(below), 0x111, 7, None); time.sleep(.5); print("the lower one, told its number while the other is up, is gone:", not first.is_alive())
u.PostMessageW(t.HWND(above), 0x111, 7, None); time.sleep(.5); u.PostMessageW(t.HWND(below), 0x111, 7, None); first.join(2); second.join(2); sys.stdout.flush()
import os; os._exit(0)
