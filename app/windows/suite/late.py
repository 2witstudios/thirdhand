"""The person comes to another window of a busy app while a step of the agent's waits in it. Theirs has to be in front afterwards,
and a key that went astray has to be told.  usage: late.py APP"""
import collections, ctypes, os, pathlib, random, re, sys, threading, time
import here, mcp
from order import EACH, Order, switch_to, t, u
from typist import Person, arrived, find_field, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME = sys.argv[1]; k = ctypes.WinDLL("kernel32"); k.CreateEventW.restype = ctypes.c_void_p; ask = k.CreateEventW(None, False, False, "ProofBusy")
class Fronts(threading.Thread):
    """Each window that comes to the front, with the milliseconds, looked at all the time."""
    def __init__(self): super().__init__(daemon=True); self.on, self.at, self.all = True, time.time(), []; self.start()
    def run(self):
        while self.on:
            now = title() or f"({u.GetForegroundWindow()})"
            if not self.all or self.all[-1][1] != now: self.all.append((round((time.time() - self.at) * 1000), now))
            time.sleep(.0005)
c = mcp.start(full=True); app = check.App(NAME); order = Order(u.FindWindowW(None, f"Proof {NAME}")); seen = collections.Counter(); when = random.Random(7)
STEPS = {"press": ("click", "Save"), "row": ("click", "Parcel {}"), "text": ("type", "Full name", "Ada {}"), "tick": ("click", "Newsletter"), "choose": ("choose", "Plan", "{}")}
HANDLES = [u.FindWindowW(None, n) for n in ("Theirs", f"Proof {NAME}")]; PID = t.DWORD(); u.GetWindowThreadProcessId(HANDLES[1], ctypes.byref(PID))
missed = []
def others():
    """The windows of the app on the screen beside its two."""
    pid, found = t.DWORD(), []
    def each(w, _):
        u.GetWindowThreadProcessId(w, ctypes.byref(pid))
        if pid.value == PID.value and w not in HANDLES and u.IsWindowVisible(t.HWND(w)): found.append(w)
        return True
    u.EnumWindows(EACH(each), 0); return found
def list_opens(before):
    """The choice from WinUI's list works in the list, a window of its own: from about 105 ms after that opened, for some 25 ms, and earlier
    on a machine where it opens faster."""
    end = time.time() + 1
    while set(others()) <= set(before) and time.time() < end: time.sleep(.001)
    time.sleep(when.choice((when.uniform(.105, .14), when.uniform(0, .105))))
try:
    find_field(app); print(f"## {NAME}", flush=True)
    for name, do in STEPS.items():
        found = tries = 0; listed = name == "choose" and NAME == "winui"  # Without the mend 1 round in 10 goes wrong there on Server 2025, and 1 in 4 on ARM: 48 miss it 1 time in 100.
        while tries < 48 if listed else found < 6 and tries < 24:
            tries += 1; order.leave(); time.sleep(.4); do_now = tuple(w.format({"row": 1001 + tries % 4, "choose": ("Team", "Enterprise", "Free")[tries % 3]}.get(name, tries)) for w in do)
            past = app.rows(); got = {}; agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, do_now)[1])); at = [0]
            own = lambda: app.rows()[len(past):]
            if NAME == "win32":
                u.PostMessageW(t.HWND(u.FindWindowW(None, f"Proof {NAME}")), 0x8000, 0, 0); agent.start(); end = time.time() + 2
                while not any(r["what"] == "a press waits" for r in own()) and time.time() < end: time.sleep(.003)
            else:
                before = others(); agent.start(); list_opens(before) if listed else time.sleep(when.uniform(0, .5)); k.SetEvent(ctypes.c_void_p(ask)); end = time.time() + 1
                while not any(r["what"] == "busy" for r in own()) and time.time() < end: time.sleep(.003)
            fronts = Fronts(); switch_to(u.FindWindowW(None, "Theirs")); came = time.time() * 1e6; person = Person(); agent.join(); time.sleep(.6); person.stop(); fronts.on = False; got["out"] += c.look(app.id)[1]
            rows = own(); heard = [r for r in rows if r["what"] in ("saved", "selected", "changed") and r["control"] != "Theirs"]; late = bool(heard) and heard[0]["at"] > came
            whole = arrived(past, past + rows, person.typed); told = "A key of the person's came" in got["out"] or "the person came to another" in got["out"]
            found += late or NAME == "win32"
            if late or NAME == "win32" or title() != "Theirs" or not (whole or told): print(f"{name}: keys whole {whole}, typed {len(person.typed)}, there {len(rows) and sum(r['control'] == 'Theirs' for r in rows)}, told {told}, {title()!r} in front at the end; ms: {fronts.all[:14]}; heard {[(round((r['at'] - came) / 1000), r['what'], str(r['value'])[:20]) for r in heard[:3]]}; {re.sub(chr(10), ' / ', got['out'])[24:170]}", flush=True)
            seen[name, "done after they came" if late else "done before or not at all", "keys whole" if whole else "KEYS LOST", "told" if told else "not told", title()] += 1
        # Where it can go wrong, some have to be done after they came. Else this shows nothing.
        hits = sum(n for (step, when_, *_), n in seen.items() if step == name and when_ == "done after they came")
        if name in {"win32": ("press", "row", "tick"), "winui": ("choose",)}.get(NAME, ()) and hits < 5: missed.append(f"{name}, {hits} of {tries}")
finally: order.close(); app.close(); mcp.stop()
for w, n in seen.items(): print(n, *w, sep=" | ")
wrong = sum(n for (_, _, keys, told, front), n in seen.items() if front != "Theirs" or (keys, told) == ("KEYS LOST", "not told"))
if wrong or missed: sys.exit(f"{wrong} rounds of {sum(seen.values())} are wrong. Too few done after they came, so this shows nothing: {missed}")
