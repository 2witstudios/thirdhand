"""A field asks in a message box as it is left, and whoever took the focus from it is held until that is closed: a thread of ours, whose input is joined with the
app's meanwhile. The person can answer the box all the same, as fast as one that they brought up themselves, and what they type the moment it is gone arrives whole,
in the window the box belonged to and in another, and in the same field as after a box they brought up themselves. If some are lost there too, no more may be lost
here. The agent's own text is there whole or not at all, and it hears as much. And as they laid the windows meanwhile, so they stay. `PROOF` is a checkout with proof/apps built.

  left.py APP...     win32 or winforms: in others no field is a window of its own, and nothing is held
"""
import collections, ctypes, os, pathlib, sys, time
import here, mcp
from order import EACH, Order, switch_to, t, u
from typist import click, title, under
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_ASKS"] = os.environ["PROOF_BESIDE"] = os.environ["THIRDHAND_TRACE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
u.GetDlgItem.restype = u.GetShellWindow.restype = t.HWND
EACH_KIND, MORE, LETTERS, wrong = 5, 20, "thequickbrownfox", []
class Threads(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD)] + [(w, t.HWND) for w in ("active", "focus", "capture", "menu", "moving", "caret")] + [("at", t.RECT)]
def cursor():
    """The control that gets the next letter."""
    of = Threads(size=ctypes.sizeof(Threads)); u.GetGUIThreadInfo(0, ctypes.byref(of)); return of.focus
def precise(): at = ctypes.c_ulonglong(); ctypes.WinDLL("kernel32").GetSystemTimePreciseAsFileTime(ctypes.byref(at)); return at.value / 1e7 - 11644473600
# thirdhand stamps its trace the same way: the system's time once, and from then on the counter that `perf_counter` reads.
BEGAN = precise() - time.perf_counter()
def now(): return BEGAN + time.perf_counter()
def says(name, bad, out): wrong.extend(f"{name}: {w}: {out}" for w, so in bad.items() if so)
def text(field, new=None):
    """What stands there, or what is put there without a key."""
    if new is not None: return u.SendMessageW(t.HWND(field), 12, 0, ctypes.c_wchar_p(new))
    now = ctypes.create_unicode_buffer(200); u.SendMessageW(t.HWND(field), 13, 200, now); return now.value
def windows(of=None):
    """The windows on the screen, or the fields for text in one of them."""
    found, kind = [], ctypes.create_unicode_buffer(99)
    @EACH
    def each(h, _): u.GetClassNameW(t.HWND(h), kind, 99); u.IsWindowVisible(t.HWND(h)) and (not of or "EDIT" in kind.value.upper()) and found.append(h); return True
    u.EnumChildWindows(t.HWND(of), each, 0) if of else u.EnumWindows(each, 0); return found
def middle(window): r = t.RECT(); u.GetWindowRect(t.HWND(window), ctypes.byref(r)); return (r.left + r.right) // 2, (r.top + r.bottom) // 2
def key(k): u.keybd_event(k, u.MapVirtualKeyW(k, 0), 0, 0); u.keybd_event(k, u.MapVirtualKeyW(k, 0), 2, 0)
def traced(): return [(float(l.split(" ", 1)[0]), l) for l in here.TRACE.read_text("utf8", errors="replace").splitlines() if l[:9].isdigit()]
def back():
    """When each focus that was asked for had been given: only then is the thread that asked for it free again."""
    return [at for at, l in traced() if l.endswith("the focus: asked for, and back")]
def box_up():
    end = time.time() + 2
    while not (box := u.FindWindowW("#32770", "Date")) and time.time() < end: time.sleep(.005)
    time.sleep(.3); return box if box and u.IsWindow(t.HWND(box)) else None

def answered(c, app, name, date, email, other, main):
    took, counted, rounds, lost, ends = collections.defaultdict(list), collections.Counter(), collections.Counter(), collections.Counter(), collections.defaultdict(collections.Counter)
    deaf = collections.Counter()
    def called(h):
        if h in (date, email, other): return {date: "Date", email: "Email", other: "Theirs"}[h]
        of, kind, words = u.GetAncestor(t.HWND(h), 2) if h else None, ctypes.create_unicode_buffer(99), ctypes.create_unicode_buffer(99); u.GetClassNameW(t.HWND(h), kind, 99); u.GetWindowTextW(t.HWND(of), words, 99)
        return "nothing" if not h else f"the window {words.value!r} itself" if of == h else f"a {kind.value} of {words.value!r}"
    def one(ours, how, where):
        kind, own = (ours, how, where), where == "its own window"; out, went_by = "", True; before = len(app.rows()); rounds[kind] += 1
        switch_to(u.GetShellWindow()); time.sleep(.3); text(date, "today"); text(email, ""); text(other, "")
        if ours:
            c.act(app.id, ("type", "Date", "ask")); lines, since = len(traced()), now()
            out = c.act(app.id, ("click", "Save") if name == "win32" and not own else ("type", "Email", "late"))[1]; until = now(); stamps = [at for at, _ in traced()[lines:]]; went_by = bool(stamps) and since <= min(stamps) and max(stamps) <= until
        else: switch_to(main); time.sleep(.2); click(*middle(date)); time.sleep(.2); text(date, "ask"); click(*middle(email))
        box = box_up(); what = f"{name}, {'the box of a step' if ours else 'their own box'}, {how}, then into {where}, round {rounds[kind]}"
        if not box: print(f"{what}: NOT COUNTED, no box. {out[:300]!r}", flush=True); return
        spot = middle(u.GetDlgItem(t.HWND(box), 2) or u.GetDlgItem(t.HWND(box), 1))
        if how == "Return" or under(*spot)[0] != "Date": switch_to(box); time.sleep(.2)
        front, had, lies, began = title(), len(back()), under(*spot)[0], now()
        if (front if how == "Return" else lies) != "Date":
            u.PostMessageW(t.HWND(box), 0x10, None, None); time.sleep(.5); print(f"{what}: NOT COUNTED, it didn't come about: in front was {front!r}, under the pointer {lies!r}", flush=True); return
        if how == "Return": key(13)
        else: click(*spot)
        while u.IsWindow(t.HWND(box)) and now() - began < 2: time.sleep(.0005)
        # A box that is shown while the focus is on its way can be deaf to the keyboard. That is the app's doing, and then they click.
        gone = not u.IsWindow(t.HWND(box)); deaf[kind] += not gone
        if not gone:
            began = now(); click(*spot)
            while u.IsWindow(t.HWND(box)) and now() - began < 2: time.sleep(.0005)
        closed, ms = not u.IsWindow(t.HWND(box)), round((now() - began) * 1000)
        if not own: click(*middle(other))
        first = called(cursor())
        for letter in LETTERS: key(ord(letter.upper())); time.sleep(.02)
        last = called(cursor()); time.sleep(.4); freed = [round((at - began) * 1000, 1) for at in back()[had:]]; stands = {called(f): text(f) for f in (date, email, other)}; again = u.FindWindowW("#32770", "Date"); held = closed and went_by and (not ours or bool(freed) and freed[0] > 0)
        if again: u.PostMessageW(t.HWND(again), 0x10, None, None); time.sleep(.2)
        there = "late" in stands["Email"]; rest = stands | {"Email": stands["Email"].replace("late", "", 1)}; whole = [f for f, v in rest.items() if v == LETTERS]; astray = {f: v for f, v in rest.items() if f not in whole and v not in ("", "ask", "today")}
        did = [r["what"] for r in app.rows()[before:] if r["what"] in ("saved", "pressed")]; counted[kind] += held; lost[kind] += not whole; ends[kind].update([(", ".join(whole), last)] if whole else []); closed and gone and took[ours].append(ms)
        print(f"{what}: {'counted' if held else 'NOT COUNTED: ' + ('the clocks differ' if not went_by else 'nothing was held' if closed else 'the box stayed')}; in front was {front!r}, over it lay {lies!r}; {'gone' if gone else 'deaf to the key, and gone by a click' if closed else 'still there'} after {ms} ms, the thread free after {freed} ms; the cursor at their first letter in {first!r}, after the last in {last!r}; there stands {stands}{', and it asked once more' if again else ''}; the agent heard {out.splitlines()[1][:170] if out.count(chr(10)) else out[:170]!r}", flush=True)
        if ours:
            says(what, {f"it is still there after {ms} ms": not gone, f"their letters lie elsewhere too: {astray}": whole and astray, f"the app also heard {did}": did, "both texts are in one field": there and "Email" in whole,
                "it says that nothing was done, and the text is there": there and "FAILED" in out, "it says that it was done, and nothing is there": own and not there and "FAILED" not in out and "NOT CONFIRMED" not in out}, out[:300])
    for n in range(EACH_KIND):
        for how in ("a click", "Return"):
            for where in ("its own window", "their other window"):
                for ours in (True, False): one(ours, how, where)
    for how in ("a click", "Return"):
        for where in ("its own window", "their other window"):
            if lost[True, how, where] == lost[False, how, where] + 1:
                print(f"{name}, {how}, then into {where}: one more round with letters lost than with their own box, so {MORE} more of each", flush=True)
                for _ in range(MORE): one(True, how, where); one(False, how, where)
            ours, own = ((of, how, where) for of in (True, False))
            # Only where the letters are, if they are whole, and the cursor ends up. Where it was just before them is printed above and changes from round to round: Windows Forms gives
            # the focus back a moment after a box is gone, theirs too.
            says(f"{name}, {how}, then into {where}", {f"the box of a step was deaf to the key {deaf[ours]} times, and their own {deaf[own]}": deaf[ours] > deaf[own], f"too few count: {counted[ours]} of {rounds[ours]} of a step's, {counted[own]} of {rounds[own]} of their own": any(counted[k] * 5 < rounds[k] * 4 for k in (ours, own)),
                f"letters lost in {lost[ours]} rounds, and with their own box in {lost[own]}": lost[ours] > lost[own], f"their letters, and then the cursor, were in {dict(ends[ours])}, and after their own box in {dict(ends[own])}": set(ends[ours]) - set(ends[own])}, "")
    print(f"{name}: counted {dict(counted)}; letters lost in {dict(lost)}; the letters, and then the cursor, in {dict(ends)}; deaf to the key {dict(deaf)}; ms until it was gone, of a step {sorted(took[True])}, their own {sorted(took[False])}", flush=True)
    says(name, {f"the box of a step is slower to go: {took}": not took[True] or not took[False] or max(took[True]) > max(took[False]) + 100}, "")

def laid_otherwise(c, app, date, main):
    """They look at the box and go to another window. Once the agent has closed the box, the app's window lies where they left it."""
    order = Order(main); order.names = {order.other: "Else", main: "the agent's", order.third: "Third"}; left_so = ["Third", "the agent's", "Else"]
    try:
        for n in range(3):
            switch_to(u.GetShellWindow()); time.sleep(.3); text(date, "today"); above = 0
            for h in order.names: u.SetWindowPos(t.HWND(h), t.HWND(above), 0, 0, 0, 0, 0x13); above = h
            c.act(app.id, ("type", "Date", "ask"), ("click", "Save")); box = box_up(); was = order.now(); switch_to(box); time.sleep(.3); click(*middle(order.third)); time.sleep(.5); left = order.now()
            _, out, _ = c.act(app.id, ("click", "OK")); time.sleep(.5); laid = order.now(); print(f"they looked at it and left, {n}: {was}, then {left}, and once it is closed {laid}", flush=True)
            says(f"win32, they looked at the box and left, {n}", {"no box, or they laid nothing otherwise, so this shows nothing": not box or left != left_so or was == left, f"the windows were laid otherwise: {laid}": laid != left}, out[:300])
    finally: order.close()

c = mcp.start(full=True)
try:
    for name in sys.argv[1:]:
        app = check.App(name)
        try:
            c.act(app.id, ("type", "Date", "today"), ("type", "Email", "findme")); time.sleep(.3); main, email = next((w, f) for w in windows() for f in windows(w) if text(f) == "findme"); date = next(f for f in windows(main) if text(f) == "today"); other = windows(u.FindWindowW(None, "Theirs"))[0]
            answered(c, app, name, date, email, other, main)
            if name == "win32": laid_otherwise(c, app, date, main)
        finally: app.close()
finally: mcp.stop()
for w in wrong[:12]: print("FAIL", w)
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
