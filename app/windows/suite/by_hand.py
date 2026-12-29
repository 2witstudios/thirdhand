"""Somebody types on a real keyboard while an agent works in another window of the same app. Every other suite makes the keys up, and those come into Windows
another way. Nobody's own windows are touched: it all goes on in one test app, which is opened and closed here, and what is noted of a key is only that there was one,
and only while one of that app's two windows is in front. `PROOF` is a checkout with proof/apps built. Nobody else's thirdhand may be running: this one takes its place.

  by_hand.py [SECONDS]     60 if nothing is said. In CI a program types instead, so there it shows only that this works.
"""
import collections, ctypes, itertools, os, pathlib, sys, threading, time
import here, mcp
from ctypes import wintypes as t
CI = "CI" in os.environ; SECONDS = int(sys.argv[1]) if len(sys.argv) > 1 else 60
if not CI and here.running("thirdhand"): sys.exit("Quit thirdhand first, by its icon beside the clock, and start this again.")
if not CI: os.environ.pop("THIRDHAND_TRACE", None)
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
from typist import Person, find_field, title
check.App.how_it_opened = lambda app, shown: ""
u, k = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"); u.CallNextHookEx.argtypes = [t.HHOOK, ctypes.c_int, t.WPARAM, t.LPARAM]; u.SetWindowsHookExW.argtypes = [ctypes.c_int, ctypes.c_void_p, t.HINSTANCE, t.DWORD]
u.SetWindowsHookExW.restype, k.GetModuleHandleW.restype, u.CallNextHookEx.restype = t.HHOOK, t.HINSTANCE, t.LPARAM
OURS, SENTENCE, TESTS = 0x33686E64, "the quick brown fox jumps over the lazy dog", ("Theirs", "Proof win32")
class Key(ctypes.Structure): _fields_ = [("key", t.DWORD), ("scan", t.DWORD), ("flags", t.DWORD), ("at", t.DWORD), ("extra", ctypes.c_size_t)]
class Keys(threading.Thread):
    """When each key went down that writes something, and which of the two windows was in front. The agent's own aren't theirs."""
    def __init__(self): super().__init__(daemon=True); self.all, self.on = [], False; self.start()
    def run(self):
        @ctypes.WINFUNCTYPE(t.LPARAM, ctypes.c_int, t.WPARAM, t.LPARAM)
        def heard(code, what, at):
            of = Key.from_address(at) if code == 0 else None
            if of and self.on and what == 0x100 and of.extra != OURS and (CI or not of.flags & 0x10) and (of.key == 32 or 48 <= of.key <= 90 or of.key >= 186) and (front := title()) in TESTS: self.all.append((time.time(), front))
            return u.CallNextHookEx(None, code, what, at)
        self.heard = heard; u.SetWindowsHookExW(13, ctypes.cast(heard, ctypes.c_void_p), k.GetModuleHandleW(None), 0); m = t.MSG()
        while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: pass

c, app, keys, told, did, answers, set_here, up = mcp.start(full=True), check.App("win32"), Keys(), 0, collections.Counter(), [], set(), []
theirs = lambda: [r for r in app.rows() if r["what"] == "changed" and r["control"] == "Theirs"]
def agent(call, step):
    global told
    ok, out, _ = c.act(app.id, step); did[call, "done" if ok else "not done"] += 1; told += out.count("A key of the person's came"); ok or answers.append(out[:300])
try:
    if CI: find_field(app)
    print(f"\nClick into the field of the small window \"Theirs\" and type this, over and over, as you usually type, until it says stop:\n\n    {SENTENCE}\n\nIt begins with your first letter and takes {SECONDS} s.\n", flush=True)
    before, keys.on = len(theirs()), True; person = Person() if CI else None; end = time.time() + 120
    while not keys.all and time.time() < end: time.sleep(.02)
    if not keys.all: sys.exit("Nobody typed for two minutes, so this shows nothing.")
    end = time.time() + SECONDS
    for n in itertools.count():
        if time.time() > end: break
        name = f"Ada {n}"; set_here.add(name)
        agent(*[("text", ("type", "Full name", name)), ("press", ("click", "Save")), ("tick", ("click", "Newsletter")), ("row", ("click", f"Parcel {1001 + n % 4}")), ("front", ("front",))][n % 5]); up.append(title()); time.sleep(.6)
    if CI: person.stop()
    print("Stop, thank you.\n", flush=True); time.sleep(1.5); keys.on = False; time.sleep(.3); told += c.look(app.id)[1].count("A key of the person's came")
    typed, arrived = len(keys.all), len(theirs()) - before; astray = [r["control"] for r in app.rows() if r["what"] == "changed" and r["control"] in ("Full name", "Email", "Note") and r["value"] not in set_here | {""}]
    longest = max((b[0] - a[0] for a, b in itertools.pairwise(keys.all)), default=0)
    print(f"typed {typed}, arrived {arrived}, the agent was told of a key {told} times; the agent's fields changed by somebody else {len(astray)} times; its steps {dict(did)}; in front after them {dict(collections.Counter(up))}; the longest pause {longest:.1f} s")
    for a in answers[:5]: print("  the agent heard:", repr(a))
    lost = typed - arrived
    wrong = [w for w, so in {"a key of theirs changed something in the agent's window": astray, f"{lost} keys arrived nowhere, and the agent was told of none": lost > 0 and not told, "more arrived than was typed, so the count is wrong": lost < 0, "too little was typed to show anything": typed < SECONDS * 2}.items() if so]
    for w in wrong: print("FAILED:", w)
    print("OK" if not wrong else ""); sys.exit(bool(wrong))
finally:
    app.close(); mcp.stop()
    if not CI: app.log.unlink(missing_ok=True)  # the test app writes down what stands in its windows
