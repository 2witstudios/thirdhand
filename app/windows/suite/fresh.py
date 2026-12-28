"""Throwaway: what lies over what when a field gets the focus, in an app that never had an active window and in one that had another.  fresh.py"""
import ctypes, os, pathlib, subprocess, sys, threading, time
import here, mcp
from order import EACH, Order, switch_to, t, u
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
    def each(h, _): u.IsWindowVisible(t.HWND(h)) and named(h) in ("Else", "Third", "Theirs", "Contract", "Proof win32") and found.append(named(h) + (" (small)" if u.IsIconic(t.HWND(h)) else "")); return True
    u.EnumWindows(each, 0); return found
class Seen(threading.Thread):
    def __init__(self): super().__init__(daemon=True); self.on, self.all, self.n = True, [], 0; self.start()
    def run(self):
        while self.on:
            now = lie(); self.n += 1
            if not self.all or self.all[-1][1] != now: self.all.append((time.time(), now))
def note(line): print(line, flush=True)
c = mcp.start(full=True)
try:
    for n in range(12):
        kind = ("opened by the agent", "opened, and they click in theirs", "never active")[n % 3]; app = None; win, field = "Proof win32", "Email"
        if kind == "never active":
            order = Order(u.FindWindowW(None, "Program Manager")); order.leave(); app = subprocess.Popen([str(PROOF / "target/release/contract-form.exe"), f"book{n}.txt", "form"]); time.sleep(1); pid, win, field = str(app.pid), "Contract", "Name"
        elif kind.startswith("opened"):
            order = Order(u.FindWindowW(None, "Program Manager")); order.leave(); ok, out, _ = c.look(r"C:\Program Files\Proof\proof-win32.exe"); note(f"opened: {ok} {out[:150]!r}"); time.sleep(1.5)
            w = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(u.FindWindowW(None, win)), ctypes.byref(w)); pid = str(w.value)
        else: app = check.App("win32"); pid, order = app.id, Order(u.FindWindowW(None, win)); order.leave()
        if "click" in kind: order.leave(); time.sleep(.7); note(f"clicked: {title()} in front")
        if "minimised" in kind: h = t.HWND(u.FindWindowW(None, win)); switch_to(h.value); time.sleep(.5); u.ShowWindow(h, 6); time.sleep(.5); order.leave(); note(f"minimised: {bool(u.IsIconic(h))}, {title()} in front")
        if "minimised" not in kind:
          for above, below in (("Else", 0), ("Third", "Else"), (win, "Third")): u.SetWindowPos(t.HWND(u.FindWindowW(None, above)), t.HWND(u.FindWindowW(None, below) if below else 0), 0, 0, 0, 0, 0x13)
        time.sleep(.5); note(f"ROUND {n} {kind} {time.time():.6f}"); seen = Seen(); ok, out, _ = c.act(pid, ("type", field, "Ada")); time.sleep(1.5); seen.on = False; seen.join()
        note(f"SEEN {n} {kind} ok {ok}, {title()} in front, {1500 / max(seen.n, 1):.2f} ms a look at most: " + "; ".join(f"{at:.6f} {w}" for at, w in seen.all))
        order.close(); subprocess.run(["taskkill", "/f", "/pid", pid], capture_output=True) if app is None or kind == "never active" else app.close(); time.sleep(.3)
finally: mcp.stop()
print(pathlib.Path("trace.txt").read_text(errors="replace"))
