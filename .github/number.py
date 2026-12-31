"""number.py FOLDER: does a file's number tell that another file was put in its place? Only made-up files, in a folder of its own."""
import ctypes as C, ctypes.wintypes as W, os, pathlib, shutil, sys, tempfile, time
k = C.WinDLL("kernel32", use_last_error=True); k.CreateFileW.restype = W.HANDLE
class ID(C.Structure): _fields_ = [("volume", C.c_ulonglong), ("id", C.c_ubyte * 16)]
def number(p):
    h = k.CreateFileW(str(p), 0, 7, None, 3, 0x02000000, None); i, b = ID(), (W.DWORD * 13)()
    assert h != W.HANDLE(-1).value, C.get_last_error()
    wide = k.GetFileInformationByHandleEx(W.HANDLE(h), 18, C.byref(i), C.sizeof(i)); old = k.GetFileInformationByHandle(W.HANDLE(h), C.byref(b)); k.CloseHandle(W.HANDLE(h)); s = os.stat(p)
    return {"wide": (i.volume, bytes(i.id)) if wide else None, "old": (b[7], b[11], b[12]) if old else None, "born": s.st_birthtime_ns, "written": s.st_mtime_ns, "size": s.st_size}
def fresh(p, text): p.write_bytes(text)
def gone_and_new(d, p): p.unlink(); fresh(p, b"bbb")
def over(d, p): fresh(d / "other.txt", b"bbb"); os.replace(d / "other.txt", p)
def aside(d, p): p.rename(d / "aside.txt"); fresh(p, b"bbb")
def in_place(d, p): fresh(p, b"bbb")
def keeps_times(d, p): s = os.stat(p); p.unlink(); fresh(p, b"bbb"); os.utime(p, ns=(s.st_atime_ns, s.st_mtime_ns))
def by_the_system(d, p): fresh(d / 'other.txt', b'bbb'); assert k.ReplaceFileW(str(p), str(d / 'other.txt'), None, 0, None, None), C.get_last_error()
def renamed_there_and_back(d, p): p.rename(d / 'a much longer name than it had before.txt'); (d / 'a much longer name than it had before.txt').rename(p)
def nothing(d, p): pass
root = pathlib.Path(tempfile.mkdtemp(prefix="number-", dir=sys.argv[1])); buf = C.create_unicode_buffer(60); k.GetVolumeInformationW(root.anchor, None, 0, None, None, None, buf, 60); kind = buf.value
try:
    for how in (nothing, gone_and_new, over, aside, keeps_times, by_the_system, in_place, renamed_there_and_back):
        same = {}; many = 20
        for n in range(many):
            d = root / f"{how.__name__}{n}"; d.mkdir(); p = d / "proof.txt"; fresh(p, b"aaa"); a = number(p); time.sleep(.02); how(d, p); b = number(p)
            for w in a: same[w] = same.get(w, 0) + (a[w] is not None and a[w] == b[w])
        print(f"{kind:6} {how.__name__:22} the same after it, of {many}:", same, "wide told" if a["wide"] else "wide NOT told", flush=True)
finally: shutil.rmtree(root)
