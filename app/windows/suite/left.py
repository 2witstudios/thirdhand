"""A field asks in a message box as it is left, and whoever took the focus from it is held until that is closed: a thread of ours, whose input is joined with the
app's meanwhile. The person can answer the box all the same, as fast as one that they brought up themselves, and what they type the moment it is gone arrives whole,
in the window the box belonged to and in another. And as they laid the windows meanwhile, so they stay. `PROOF` is a checkout with proof/apps built.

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
EACH_KIND, LETTERS, wrong = 5, "thequickbrownfox", []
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
def back():
    """When each focus that was asked for had been given: only then is the thread that asked for it free again."""
    return [float(l.split(" ", 1)[0]) for l in here.TRACE.read_text("utf8", errors="replace").splitlines() if l.endswith("the focus: asked for, and back")]
def box_up():
    end = time.time() + 2
    while not (box := u.FindWindowW("#32770", "Date")) and time.time() < end: time.sleep(.005)
    time.sleep(.3); return box if box and u.IsWindow(t.HWND(box)) else None

def answered(c, app, name, date, email, other, main):
    took, counted, lost = collections.defaultdict(list), collections.Counter(), collections.Counter(); kinds = [(ours, how, where) for how in ("a click", "Return") for where in ("its own window", "their other window") for ours in (True, False)]
    for n in range(EACH_KIND * len(kinds)):
        ours, how, where = kind = kinds[n % len(kinds)]; own = where == "its own window"; field = email if own else other; out = ""; before = len(app.rows())
        switch_to(u.GetShellWindow()); time.sleep(.3); text(date, "today"); text(email, ""); text(other, "")
        if ours: c.act(app.id, ("type", "Date", "ask")); out = c.act(app.id, ("click", "Save") if name == "win32" and not own else ("type", "Email", "late"))[1]
        else: switch_to(main); time.sleep(.2); click(*middle(date)); time.sleep(.2); text(date, "ask"); click(*middle(email))
        box = box_up(); what = f"{name}, {'the box of a step' if ours else 'their own box'}, {how}, then into {where}, round {n}"
        if not box: print(f"{what}: NOT COUNTED, no box. {out[:300]!r}", flush=True); continue
        spot = middle(u.GetDlgItem(t.HWND(box), 2) or u.GetDlgItem(t.HWND(box), 1)); lies = under(*spot)[0]
        if how == "Return" or lies != "Date": switch_to(box); time.sleep(.2)
        front, had, began = title(), len(back()), time.time()
        if how == "Return": key(13)
        else: click(*spot)
        while u.IsWindow(t.HWND(box)) and time.time() - began < 5: time.sleep(.0005)
        gone, ms = not u.IsWindow(t.HWND(box)), round((time.time() - began) * 1000)
        if not own: click(*middle(other))
        for letter in LETTERS: key(ord(letter.upper())); time.sleep(.02)
        time.sleep(.4); freed = [round((at - began) * 1000) for at in back()[had:]]; now, again = text(field), u.FindWindowW("#32770", "Date"); held = not ours or bool(freed) and freed[0] >= 0
        if again: u.PostMessageW(t.HWND(again), 0x10, None, None); time.sleep(.2)
        did = [r["what"] for r in app.rows()[before:] if r["what"] in ("saved", "pressed")]; counted[kind] += held; lost[kind] += now != LETTERS; gone and took[ours].append(ms)
        print(f"{what}: {'counted' if held else 'NOT COUNTED, nothing was held'}; in front was {front!r}, over it lay {lies!r}; gone {gone} after {ms} ms, the thread free after {freed} ms; they typed {LETTERS!r}, there stands {now!r}{', and it asked once more' if again else ''}", flush=True)
        if ours: says(what, {f"it is still there after {ms} ms": not gone, f"their letters: {now!r}, in the field of the agent {text(email)!r}": now != LETTERS, f"the app also heard {did}": did, "the agent's text was put there": "late" in text(email)}, out[:300])
    print(f"{name}: counted {dict(counted)}; letters lost in {dict(lost)}; ms until it was gone, of a step {sorted(took[True])}, their own {sorted(took[False])}", flush=True)
    says(name, {f"too few of {kind} count: {counted[kind]} of {EACH_KIND}": counted[kind] < EACH_KIND - 1 for kind in kinds}, ""); says(name, {f"the box of a step is slower to go: {took}": not took[True] or not took[False] or max(took[True]) > max(took[False]) + 100}, "")

def laid_otherwise(c, app, date, main):
    """They look at the box and go to another window. Once the agent has closed the box, the app's window lies where they left it."""
    order = Order(main); order.names = {order.other: "Else", main: "the agent's", order.third: "Third"}; left_so = ["Third", "the agent's", "Else"]
    try:
        for n in range(3):
            switch_to(u.GetShellWindow()); time.sleep(.3); text(date, "today"); above = 0
            for h in order.names: u.SetWindowPos(t.HWND(h), t.HWND(above), 0, 0, 0, 0, 0x13); above = h
            c.act(app.id, ("type", "Date", "ask"), ("click", "Save")); box = box_up(); was = order.now(); switch_to(box); time.sleep(.3); click(*middle(order.third)); time.sleep(.5); left = order.now()
            _, out, _ = c.act(app.id, ("click", "OK")); time.sleep(.5); now = order.now(); print(f"they looked at it and left, {n}: {was}, then {left}, and once it is closed {now}", flush=True)
            says(f"win32, they looked at the box and left, {n}", {"no box, or they laid nothing otherwise, so this shows nothing": not box or left != left_so or was == left, f"the windows were laid otherwise: {now}": now != left}, out[:300])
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
