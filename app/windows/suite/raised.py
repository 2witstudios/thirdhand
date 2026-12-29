"""An agent types into a field, or puts the cursor there, in an app behind the person's window. Whatever has to be done for that, the app's window doesn't
stay over theirs, their next click lands in their own window, and all windows lie in the order they had: with one window of the app, with two, and with a dialog
of it open. An app is brought up only by its first focus, so each round has an app of its own. `PROOF` is a checkout with proof/apps built.  usage: raised.py APP...
"""
import ctypes, os, pathlib, sys, threading, time
import here, mcp
from order import EACH, Order, t, u
from typist import click, title
if "CI" not in os.environ: sys.exit("this takes the front and the pointer. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
u.WindowFromPoint.restype = u.GetAncestor.restype = t.HWND
ROUNDS, FRAME, wrong = 3, 16, []  # what is over theirs for less than one picture of the screen isn't seen
def named(h): text = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(h), text, 99); return text.value
HIDDEN = set()
def cloaked(h):
    """Whether Windows keeps it from the screen, though it says that it shows: a window of the system's that waits, or one on another desktop. Nobody sees whether another goes past it, and thirdhand doesn't count it either."""
    is_ = t.DWORD(); ctypes.windll.dwmapi.DwmGetWindowAttribute(t.HWND(h), 14, ctypes.byref(is_), 4); return is_.value
def lie():
    """Every window that the person can see and that has a name, the topmost first."""
    found = []
    @EACH
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and named(h): HIDDEN.add((named(h), cloaked(h))) if cloaked(h) else found.append(named(h))
        return True
    u.EnumWindows(each, 0); return found
def place(h): r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
class Over(threading.Thread):
    """How many ms a window lies over theirs, looked at all the time."""
    def __init__(self, window, theirs): super().__init__(daemon=True); self.of, self.on, self.ms = (window, theirs), True, 0; self.start()
    def run(self):
        last = time.perf_counter()
        while self.on:
            all_ = []
            @EACH
            def each(h, _): h in self.of and all_.append(h); return len(all_) < 1
            u.EnumWindows(each, 0); now = time.perf_counter(); self.ms += (now - last) * 1000 * (all_ == [self.of[0]]); last = now
    def stop(self): self.on = False; self.join(); return round(self.ms)

c = mcp.start(full=True); print("| App | Has open | Step | Over theirs, ms | Their next click landed in | The order after |\n|---|---|---|---|---|---|", flush=True)
try:
    for name in sys.argv[1:]:
        classic = name in ("win32", "winforms")  # elsewhere a click into a field needs the front, and borrows it
        for n in range(ROUNDS * 3 * (1 + classic)):
            has, step = ("one window", "two windows", "a dialog")[n % 3], ("type", "click")[n // 3 % (1 + classic)]; os.environ["PROOF_BESIDE"] = "1" if n % 3 == 1 else "0"
            app = check.App(name); order = Order(u.FindWindowW(None, f"Proof {name}"))
            try:
                order.leave(); field = "New name" if has == "a dialog" else "Email"
                if has == "a dialog": c.act(app.id, ("click", "Rename…")); time.sleep(.5)
                theirs = order.other; window = has == "a dialog" and u.FindWindowW(None, "Rename") or u.FindWindowW(None, f"Proof {name}")  # WinUI draws a dialog inside its window
                # Theirs lies right over the middle of the agent's, and another of theirs between the two.
                x, y, right, bottom = place(window); u.SetWindowPos(t.HWND(theirs), t.HWND(0), x + 20, y + 20, 260, 120, 0x10); u.SetWindowPos(t.HWND(order.third), t.HWND(theirs), x + 40, y + 40, 260, 120, 0x10); time.sleep(.3); spot = x + 150, y + 110
                before, at = lie(), title(); watch = Over(window, theirs); ok, out, _ = c.act(app.id, (step, field, "Ada") if step == "type" else (step, field)); time.sleep(.5); after, ms = lie(), watch.stop()
                click(*spot); time.sleep(.3); got = title(); same = after == before
                print(f"| {name} | {has} | {step} | {ms} | {got} | {'the same' if same else f'{before[:6]} -> {after[:6]}'} |", flush=True)
                wrong += [f"{name}, {has}, {step}, round {n}: {w}: {out[:300]}" for w, so in {f"they weren't in their window, or the agent's isn't under it, so this shows nothing: {at} in front of {before}": at != "Else" or before.index("Else") > before.index(named(window)), "it wasn't done": not ok, f"over theirs for {ms} ms": ms >= FRAME, f"their click landed in {got}": got != "Else", f"another order: {before} -> {after}": not same}.items() if so]
            finally: order.close(); app.close()
finally: mcp.stop()
for w in wrong[:12]: print("FAIL", w)
print(f"not counted, since they are cloaked: {sorted(HIDDEN) or 'none'}\n{len(wrong)} wrong"); sys.exit(bool(wrong))
