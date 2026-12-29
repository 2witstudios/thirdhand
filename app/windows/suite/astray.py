"""Measuring, never merged: they click into another window of an app just as an agent types into the first, many times. Of each try in which a letter of theirs is
nowhere: what was in front, which window had the keys, what thirdhand did, and when. Every fourth try has no agent.  usage: astray.py APP MINUTES"""
import collections, ctypes, os, pathlib, random, sys, threading, time
import here, mcp
from order import Order, t, u
from typist import Person, arrived, find_field, into, title, whose
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_BESIDE"] = os.environ["THIRDHAND_TRACE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME, END = sys.argv[1], time.time() + 60 * float(sys.argv[2]); CAME = ("the person came to another window of this app", "A key of the person's came while the app had the keyboard")
u.GetAncestor.restype = t.HWND
class Threads(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD)] + [(w, t.HWND) for w in ("active", "focus", "capture", "menu", "moving", "caret")] + [("at", t.RECT)]
def precise(): at = ctypes.c_ulonglong(); ctypes.WinDLL("kernel32").GetSystemTimePreciseAsFileTime(ctypes.byref(at)); return at.value / 1e7 - 11644473600
BEGAN = precise() - time.perf_counter()  # as thirdhand's trace is stamped
def now(): return BEGAN + time.perf_counter()
def words(h):
    if not h: return "nothing"
    top, text, kind = u.GetAncestor(t.HWND(h), 2), ctypes.create_unicode_buffer(99), ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(top), text, 99); u.GetClassNameW(t.HWND(h), kind, 99)
    return f"{kind.value} in {text.value!r}" if top != h else f"{kind.value} {text.value!r} itself"
class Watch(threading.Thread):
    """Every ms: the window in front, and the one that gets the keys."""
    def __init__(self, app): super().__init__(daemon=True); self.app, self.on, self.seen = app, True, []; self.start()
    def run(self):
        was = None
        while self.on:
            of = Threads(size=ctypes.sizeof(Threads)); u.GetGUIThreadInfo(0, ctypes.byref(of)); is_ = (u.GetForegroundWindow(), of.active, of.focus, of.capture, of.menu, of.flags)
            if is_ != was: was = is_; self.seen.append((now(), whose(self.app), *(words(h) for h in is_[:4]), "a menu" if of.menu else "", of.flags))
            time.sleep(.001)
    def stop(self): self.on = False; self.join(); return self.seen
said = None
def clicks_at(field, later):
    """They click so long after thirdhand has looked for lists that are open, which is right before it asks for the focus."""
    end, line = now() + .6, b""
    while b"shut:" not in line and now() < end: line += said.read()
    end = now() + later
    while now() < end: pass
    at = now(); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); return at
c = mcp.start(full=True); app = check.App(NAME); theirs, tries, lost, blinks, shown = "Theirs", collections.Counter(), collections.Counter(), collections.Counter(), 0
order = Order(u.FindWindowW(None, f"Proof {NAME}")); seed = random.randrange(1 << 30); when = random.Random(seed); n = 0
def tell(what, n, clicked, person, watch, rows, out, began):
    ms = lambda at: round((at - clicked) * 1000, 1)
    print(f"{what} try {n}: in ms from their click; the agent's call from {ms(began)}; typed {person.typed}; the answer {out[:260]!r}", flush=True)
    for at, line in sorted([(at, f"SEEN front {f!r} ({w}); active {a!r}; keys to {k!r}; capture {cap!r} {menu} {flags}") for at, w, f, a, k, cap, menu, flags in watch]
        + [(person.began + at / 1000, f"LETTER {letter}") for at, letter, _ in person.saw if letter] + [(r["at"] / 1e6, f"APP {r['what']} {r['control']!r} {str(r['value'])[-60:]!r}") for r in rows]
        + [(float(l.split(" ", 1)[0]), "OURS " + l.split(" ", 1)[1]) for l in here.TRACE.read_text("utf8", errors="replace").splitlines()[-400:] if l[:9].isdigit() and float(l.split(" ", 1)[0]) >= min(began, clicked) - .05]): print(f"   {ms(at):8} {line}", flush=True)
try:
    field = find_field(app); close = collections.Counter()
    while time.time() < END:
        n += 1; agent_ = n % 8 != 0; order.leave(); past = app.rows(); before = len(past); got = {"out": ""}; watch = Watch(app.process.pid); u.SetCursorPos(*field); said = open(here.TRACE, 'rb'); said.seek(0, 2); began = now()
        agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("type", "Full name", f"Eve {n}"), ("click", "Email"))[1]) if agent_ else time.sleep(.3)); agent.start(); clicked = clicks_at(field, when.uniform(0, 7) / 1000); time.sleep(.05); [u.keybd_event(35, u.MapVirtualKeyW(35, 0), f, 0) for f in (1, 3)]; time.sleep(.2)
        person = Person(app.process.pid); agent.join(); time.sleep(.5); person.stop(); time.sleep(.1); seen = watch.stop(); rows, out = app.rows()[before:], got["out"]
        ours = [(float(l.split(' ', 1)[0]), l) for l in here.TRACE.read_text('utf8', errors='replace').splitlines()[-300:] if l[:9].isdigit() and float(l.split(' ', 1)[0]) >= began]
        join = next((at for at, l in ours if 'the focus: joined' in l or 'the focus: LEFT' in l), None); hear = next((at for at, l in ours if 'their click is heard' in l), None); refused = any('the focus: LEFT' in l for _, l in ours)
        if join and hear and join - began < .4: close['join %+d ms after the click was heard' % max(-9, min(9, round((join - hear) * 1000)))] += 1; close['left, they come'] += refused
        kind = "with an agent" if agent_ else "without"; tries[kind] += 1; whole = arrived(past, past + rows, person.typed); told = any(w in out for w in CAME); fronts = [f for at, _, f, *_ in seen if at > clicked]; there = next((i for i, f in enumerate(fronts) if theirs in f), len(fronts)); blink = any(theirs not in f for f in fronts[there:]); blinks[kind, "lost" if not whole else "whole"] += blink
        if not whole and hear and join: lost['join %+.1f ms after' % ((join - hear) * 1000)] += 1
        if not whole: lost[kind, "told" if told else "NOT TOLD"] += 1
        if not whole and (not told or lost[kind, "told"] < 4) or whole and blink and shown < 6:
            shown += whole; tell("LOST" + (", told" if told else ", NOT TOLD") if not whole else "WHOLE, though theirs left the front", n, clicked, person, seen, rows, out, began)
finally: order.close(); app.close(); mcp.stop()
print(f"ASTRAY {NAME}, seed {seed}: tries {dict(tries)}; lost {dict(lost)}; {dict(sorted(close.items()))}; theirs left the front after it had come, in {dict(blinks)}")
