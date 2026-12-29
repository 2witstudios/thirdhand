"""The computer is locked while a step waits for the app, which is busy as a field is left. Once the app goes on, the step does nothing. This locks the
computer, and nobody unlocks a hosted one: so it is the last thing a job does, and one round is all there is.  usage: locked_late.py press|text"""
import ctypes, os, pathlib, sys, threading, time, winreg
import here, mcp
from ctypes import wintypes as t
if "CI" not in os.environ: sys.exit("this locks the computer. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_ASKS"] = os.environ["THIRDHAND_TRACE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
u, w = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("wtsapi32")
step, does = {"press": (("click", "Save"), "saved"), "text": (("type", "Email", "late"), "changed")}[sys.argv[1]]
def locked():
    """What Windows says of this session: 0 is locked, 1 is unlocked."""
    said, size = ctypes.c_void_p(), t.DWORD(); w.WTSQuerySessionInformationW(None, -1, 25, ctypes.byref(said), ctypes.byref(size))
    flags = ctypes.cast(said, ctypes.POINTER(t.LONG))[4]; w.WTSFreeMemory(said); return flags == 0
# Some hosted machines sign in again by themselves, one of them within a second.
with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", 0, winreg.KEY_SET_VALUE) as key: [winreg.SetValueEx(key, name, 0, winreg.REG_SZ, "0") for name in ("AutoAdminLogon", "ForceAutoLogon")]
c = mcp.start(full=True); app = check.App("win32")
def one(lock):
    c.act(app.id, ("type", "Date", "today"), ("type", "Email", "ada")); c.act(app.id, ("type", "Date", "busy")); before = len(app.rows()); got, at, open_again = {}, None, None
    own = lambda what: next((r["at"] for r in app.rows()[before:] if r["what"] == what), None)
    agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, step)[1])); agent.start(); end = time.time() + 5
    while not (busy := own("busy")) and time.time() < end: time.sleep(.002)
    if lock:
        done = u.LockWorkStation(); print(f"asked to lock: {done}, {ctypes.get_last_error()}", flush=True)
        while not locked() and time.time() < end: time.sleep(.002)
        at = time.time() * 1e6 if locked() else None
        while time.time() < end - .5:
            if not open_again and not locked(): open_again = time.time() * 1e6
            time.sleep(.002)
    agent.join(); time.sleep(1); did = own(does); ms = lambda x: x and round((x - busy) / 1000)
    print(f"{'locked' if lock else 'as it is'}: busy for 1200 ms, locked after {ms(at)} ms and open again after {ms(open_again)}, {does} after {ms(did)} ms; the agent heard {got['out'][:500]!r}", flush=True); return busy, at, open_again, did, got["out"]
try:
    busy, _, _, did, out = one(False)
    if not busy or not did: sys.exit("without a lock the step isn't done after the wait, so this shows nothing")
    busy, at, open_again, did, out = one(True)
    if not at or at - busy > 1.15e6: sys.exit("the lock didn't come while the step waited, so this shows nothing")
    if open_again: sys.exit("the computer was opened again by itself, so this shows nothing")
    if did or "The computer is locked" not in out: sys.exit("the step was done on a locked computer, or the agent isn't told of the lock")
    print("nothing was done once it was locked")
finally: print((here.TRACE.read_text("utf8", errors="replace"))[-1500:]); app.close(); mcp.stop()
