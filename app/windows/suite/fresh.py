"""Throwaway: what lies over what when a field gets the focus, in an app that never had an active window and in one that had another.  fresh.py"""
import ctypes, os, pathlib, subprocess, sys, threading, time
import here, mcp
from order import EACH, Order, t, u
from typist import title
if "CI" not in os.environ: sys.exit("CI only")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
def named(h): text = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(h), text, 99); return text.value
def lie():
    found = []
    @EACH
    def each(h, _): u.IsWindowVisible(t.HWND(h)) and named(h) in ("Else", "Third", "Theirs", "Contract", "Proof win32") and found.append(named(h)); return True
    u.EnumWindows(each, 0); return found
class Seen(threading.Thread):
    def __init__(self): super().__init__(daemon=True); self.on, self.all, self.n = True, [], 0; self.start()
    def run(self):
        while self.on:
            now = lie(); self.n += 1
            if not self.all or self.all[-1][1] != now: self.all.append((time.time(), now))
def note(line): open("trace.txt", "a").write(line + "\n")
c = mcp.start(full=True)
try:
    for n in range(12):
        kind = ("never active", "active in another")[n % 2]
        if n % 2: app = check.App("win32"); pid, win, field, order = app.id, "Proof win32", "Email", Order(u.FindWindowW(None, "Proof win32")); order.leave()
        else:
            order = Order(u.FindWindowW(None, "Program Manager")); order.leave(); app = subprocess.Popen([str(PROOF / "target/release/contract-form.exe"), f"book{n}.txt", "form"]); time.sleep(1); pid, win, field = str(app.pid), "Contract", "Name"
        for above, below in (("Else", 0), ("Third", "Else"), (win, "Third")): u.SetWindowPos(t.HWND(u.FindWindowW(None, above)), t.HWND(u.FindWindowW(None, below) if below else 0), 0, 0, 0, 0, 0x13)
        time.sleep(.5); note(f"ROUND {n} {kind} {time.time():.6f}"); seen = Seen(); ok, out, _ = c.act(pid, ("type", field, "Ada")); time.sleep(1.5); seen.on = False; seen.join()
        note(f"SEEN {n} {kind} ok {ok}, {title()} in front, {1500 / max(seen.n, 1):.2f} ms a look at most: " + "; ".join(f"{at:.6f} {w}" for at, w in seen.all))
        order.close(); app.kill() if n % 2 == 0 else app.close(); time.sleep(.3)
finally: mcp.stop()
print(pathlib.Path("trace.txt").read_text(errors="replace"))
