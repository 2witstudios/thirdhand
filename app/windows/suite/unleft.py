"""An app can take a text only once its field is left. An agent writes in one and presses Save: what is saved is what it wrote, or nothing was pressed and the
answer says why. The person is in another window of the app, or in another app, comes or goes between the two, or does something to the field. Their window stays
in front, the windows keep their order, and the cursor of another app of theirs stays where it is. And they come back just as Save is
about to be pressed: the app and thirdhand stop for their click, each time a little further on. `PROOF` is a checkout with proof/apps built.

  unleft.py APP [ROUNDS]     win32 or winforms
"""
import collections, ctypes, os, pathlib, sys, threading, time
import here, mcp
from order import Order, t, u
from typist import click, find_field, into, title, under
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 5; FORMS = NAME == "winforms"
NOT_PRESSED, LOOK, SAVE = "Nothing was pressed. Text you typed", "look at what it saved", ("click", "Save")
c = mcp.start(full=True); app = check.App(NAME); order = Order(u.FindWindowW(None, f"Proof {NAME}")); order.names = {order.agents: "the agent's", order.other: "their other", order.third: "their third", u.FindWindowW(None, "Theirs"): "theirs"}
k, nt, H = ctypes.WinDLL("kernel32"), ctypes.WinDLL("ntdll"), ctypes.c_void_p; k.OpenThread.restype = k.OpenProcess.restype = H
class Info(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), *[(n, t.HWND) for n in ("active", "focus", "capture", "menu", "moves", "caret")], ("at", t.RECT)]
wrong, table = [], collections.defaultdict(collections.Counter)

def act(*steps): return c.act(app.id, *steps)[1]
def write(field, text): return act(("type", field, text))
def there():
    """They click into their own window of the app. If that didn't take them there, what follows shows nothing."""
    into(field)
    if title() != "Theirs": wrong.append(f"they went to their window, round -: {title()!r} is in front, and under the click lay {under(*field)}, in the order {order.now()}")
def cursor():
    """The window in front, and what has the cursor in it."""
    info = Info(size=ctypes.sizeof(Info)); front = u.GetForegroundWindow(); u.GetGUIThreadInfo(u.GetWindowThreadProcessId(t.HWND(front), None), ctypes.byref(info)); return front, info.focus
def control(words):
    """The control that shows this, as Windows knows it."""
    found = []
    @ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
    def each(h, _):
        text = ctypes.create_unicode_buffer(200); u.SendMessageW(t.HWND(h), 13, 200, text)
        if text.value == words: found.append(h)
        return True
    u.EnumChildWindows(t.HWND(order.agents), each, 0); return found[0]
def middle_of(words): r = t.RECT(); u.GetWindowRect(t.HWND(control(words)), ctypes.byref(r)); return (r.left + r.right) // 2, (r.top + r.bottom) // 2
def has_cursor(of):
    """What has the focus in this app, in front or not."""
    info = Info(size=ctypes.sizeof(Info)); u.GetGUIThreadInfo(of, ctypes.byref(info)); return info.focus
class Held:
    """The app's thread, or all of thirdhand, does nothing meanwhile."""
    def __init__(self, thread=0): self.thread, self.of = thread, [k.OpenThread(2, False, thread)] if thread else [k.OpenProcess(0x800, False, p) for p in here.pids("at-full")]; assert all(self.of), "it can't be held"
    def __enter__(self): [(k.SuspendThread if self.thread else nt.NtSuspendProcess)(H(h)) for h in self.of]
    def __exit__(self, *_): [((k.ResumeThread if self.thread else nt.NtResumeProcess)(H(h)), k.CloseHandle(H(h))) for h in self.of]
def between(does, of, later):
    """Starts a step. Once the field has the focus, and this much later, they click into their window. Whether it ever had it."""
    thread = u.GetWindowThreadProcessId(t.HWND(order.agents), None); app_held, ours_held = Held(thread), Held(); does.start(); end = time.perf_counter() + 3
    while has_cursor(thread) != of:
        if time.perf_counter() > end: return False
    at = time.perf_counter() + later
    while time.perf_counter() < at: pass
    with app_held:
        with ours_held:
            click(*field); at = time.perf_counter() + .01
            while u.GetForegroundWindow() and time.perf_counter() < at: pass
        time.sleep(.015)
    return True
def key(code): u.keybd_event(code, u.MapVirtualKeyW(code, 0), 0, 0); u.keybd_event(code, u.MapVirtualKeyW(code, 0), 2, 0); time.sleep(.15)

# Each does what comes before Save. `new` is what the agent writes, and each gives what is to be saved.
def stays(new): there(); write("Email", new); return new
def came(new): order.leave(); write("Email", new); there(); return new
def gone(new): there(); write("Email", new); order.leave(); return new
def elsewhere(new): order.leave(); write("Email", new); return new
def two(new): there(); write("Full name", f"Ada {new}"); write("Email", new); order.leave(); return new
def nothing(new): order.leave(); write("Email", new); act(SAVE); there(); return new
def changed(new): there(); write("Email", new); click(*middle_of(new)); key(35); key(0x51); there(); return new + "q"
def entered(new): there(); write("Full name", f"Eva {new}"); write("Email", new); [(click(*middle_of(w)), time.sleep(.15)) for w in (f"Eva {new}", new, "Check")]; there(); return new
ROWS = {"they stay in the other window": (stays, False), "they come between the two": (came, not FORMS), "there for the text, gone for Save": (gone, True), "in another app": (elsewhere, True),
    "two fields, gone for Save": (two, True), "no field is open, in the other window": (nothing, True), "they changed the field": (changed, True), "they left the fields themselves (known limit)": (entered, False)}
try:
    field = find_field(app)
    for n in range(ROUNDS):
        for m, (name, (before, pressed)) in enumerate(ROWS.items()):
            new = f"ada{n}x{m}@example.com"; want = before(new); time.sleep(.3); past = len(app.rows()); where, lay = cursor(), order.now(); out = act(SAVE); time.sleep(.4); rows = app.rows()[past:]
            theirs_now = FORMS and before is changed  # they haven't left it, so what the app has of it is theirs to see to
            saved = [r["value"] for r in rows if r["what"] == "saved"]; refused = NOT_PRESSED in out
            for w, so in {"it wasn't pressed": pressed and refused, "it was pressed, and the app hasn't got the text": not pressed and not refused, f"saved {len(saved)} times": len(saved) != pressed,
                f"the app has the old text: {saved}": any(s["email"] != want or not theirs_now and {s["kept"], s.get("valid", want)} != {want} for s in saved), f"the other field: {saved}": before is two and any(s["name"] != f"Ada {new}" for s in saved),
                f"another window in front, or another cursor: {title()}": cursor() != where, f"the windows lie otherwise: {lay}, {order.now()}": order.now() != lay}.items():
                if so: wrong.append(f"{name}, round {n}: {w}: {[r['what'] + ' ' + r['control'] for r in rows]}: {out[:400]}")
            table[name]["not pressed" if refused else "pressed", "nothing" if not saved else "what was written" if saved[-1]["kept"] == want else "their text, not left yet" if theirs_now and saved[-1]["email"] == want else "THE OLD TEXT"] += 1
            if refused:  # and pressed again once they have left the app
                order.leave(); past = len(app.rows()); out = act(SAVE); time.sleep(.4); saved = [r["value"] for r in app.rows()[past:] if r["what"] == "saved"]
                table[name + ", then in another app"]["not pressed" if NOT_PRESSED in out else "pressed", "nothing" if not saved else "what was written" if saved[-1]["kept"] == want else "THE OLD TEXT"] += 1
                if len(saved) != 1 or {saved[0]["email"], saved[0]["kept"], saved[0].get("valid", want)} != {want}: wrong.append(f"{name}, round {n}: pressed again when they had left the app: {saved}: {out[:400]}")
    # A field that can't be left with that in it: its app says so, and nothing is saved, as when the person does it.
    for n in range(ROUNDS if FORMS else 0):
        order.leave(); write("Email", f"bad{n}"); past = len(app.rows()); out = act(SAVE); time.sleep(.4); rows = [r["what"] for r in app.rows()[past:]]
        shown = c.look(app.id)[1]; asked = rows.count("asked"); table["the app refuses the text"]["asked " + str(asked), "SAVED" if "saved" in rows else "nothing"] += 1
        if asked != 1 or "saved" in rows or "confirmed: click" in out or "That is no address" not in out + shown: wrong.append(f"the app refuses the text, round {n}: {rows}: {out[:500]}")
        act(("click", "OK")); time.sleep(.3); write("Email", f"good{n}@example.com"); act(SAVE)
    # A field that switches Save off as it is left, and an app that lets nothing else have the focus: the agent hears that Save is off, or that it should look at what was saved.
    for n in range(ROUNDS if FORMS else 0):
        for name, text in {"leaving the field switches Save off": f"off{n}", "Save doesn't get the focus": f"back{n}"}.items():
            order.leave(); write("Email", text); past = len(app.rows()); out = act(SAVE); time.sleep(.4); saved = any(r["what"] == "saved" for r in app.rows()[past:]); told = LOOK in out
            table[name]["pressed" if " 1 failed" not in out else "not pressed", "something" if saved else "nothing"] += 1
            if (saved or "It is disabled." not in out if text[0] == "o" else not told) or "confirmed: click" in out: wrong.append(f"{name}, round {n}: saved {saved}, told {told}: {out[:500]}")
            write("Email", f"good{n}@example.com"); act(SAVE)
    # They come back between the field that is left and Save. The old text is never saved untold.
    ended = []
    for n in range(40):
        new = f"eve{n}@example.com"; name = "they come back just before Save"; there(); write("Email", new); order.leave(); time.sleep(.2); past, said = len(app.rows()), []
        does = threading.Thread(target=lambda: said.append(act(SAVE))); of = control(new); hit = between(does, of, n / 5000); does.join(); time.sleep(.4)
        out, saved = said[0], [r["value"] for r in app.rows()[past:] if r["what"] == "saved"]; refused = NOT_PRESSED in out; ended.append(refused or "just as this one took the keyboard" in out)
        old = any(s["kept"] != new for s in saved); table[name]["not pressed" if refused else "ended as they came" if ended[-1] else "pressed", "nothing" if not saved else "THE OLD TEXT" if old else "what was written"] += 1
        print(f"{n / 5} ms after the field got the focus ({hit}): saved {[s['kept'] for s in saved]}, {title()!r} is in front: {out[:160]!r}")
        if not hit or old and LOOK not in out or refused and saved: wrong.append(f"{name}, round {n}: the field had the focus {hit}, saved {saved}: {out[:500]}")
        order.leave(); act(SAVE)
    if sum(ended) < 5 or ended[-1]: wrong.append(f"they come back just before Save, round -: they missed the moment, so this shows nothing: {ended}")
finally: order.close(); app.close(); mcp.stop()
print(f"\n### {NAME}: Save after a text\n\n| The person | Save was | The app saved | Times |\n|---|---|---|---|")
for name, of in table.items():
    for seen, k in of.items(): print(f"| {name} | " + " | ".join(seen) + f" | {k} |")
some = collections.Counter()  # three of each row are enough to read
for w in wrong:
    row = w.split(", round")[0]; some[row] += 1
    if some[row] < 4: print(f"FAIL {w}")
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
