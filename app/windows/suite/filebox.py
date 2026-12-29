"""An app that opens Windows' own window for files in the folder it is given, once, and says which file it got.
usage: filebox.py open|save FOLDER"""
import ctypes, json, sys
from ctypes import wintypes as t
d = ctypes.WinDLL("comdlg32"); u = ctypes.WinDLL("user32"); u.SetProcessDPIAware()
class Ask(ctypes.Structure):
    _fields_ = [("size", t.DWORD), ("owner", t.HWND), ("inst", t.HINSTANCE), ("filter", t.LPCWSTR), ("custom", t.LPWSTR), ("ncustom", t.DWORD), ("nfilter", t.DWORD), ("file", ctypes.c_void_p), ("nfile", t.DWORD), ("title", t.LPWSTR), ("ntitle", t.DWORD),
                ("folder", t.LPCWSTR), ("caption", t.LPCWSTR), ("flags", t.DWORD), ("a", t.WORD), ("b", t.WORD), ("ending", t.LPCWSTR), ("c", t.LPARAM), ("hook", ctypes.c_void_p), ("template", t.LPCWSTR), ("res", ctypes.c_void_p), ("res2", t.DWORD), ("more", t.DWORD)]
u.CreateWindowExW.restype = t.HWND; u.CreateWindowExW.argtypes = [t.DWORD, t.LPCWSTR, t.LPCWSTR, t.DWORD] + [ctypes.c_int] * 4 + [t.HWND, t.HMENU, t.HINSTANCE, t.LPVOID]
how, folder = sys.argv[1:]
owner = u.CreateWindowExW(0, "STATIC", "Filebox", 0x10CF0000, 60, 60, 900, 600, None, None, None, None)
file = ctypes.create_unicode_buffer("new.txt" if how == "save" else "", 32768); ask = Ask(); ask.size = ctypes.sizeof(ask); ask.owner = owner; ask.filter = "All\0*.*\0\0"; ask.file = ctypes.addressof(file); ask.nfile = 32768; ask.folder = folder
# As browsers ask for it: it stays in its folder, a file to open has to be there, and one that would be replaced is asked about.
ask.flags = 0x80000 | 0x800000 | 0x8 | (0x2 if how == "save" else 0x1800)
got = (d.GetSaveFileNameW if how == "save" else d.GetOpenFileNameW)(ctypes.byref(ask)); print(json.dumps({"got": bool(got), "file": file.value if got else None}), flush=True)
