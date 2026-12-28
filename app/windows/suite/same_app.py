"""The person types in one window of an app while an agent works in another window of that same app. All windows of an app share one keyboard focus, so
whatever gives it to the agent's window takes what the person types along: into the agent's form, and it is saved there. Not one key may go astray, and
each step is heard by the app or refused with the reason. The person has windows of another app too, over and under the agent's, and the order of them all stays
as it is: putting back only the window they are in would leave the agent's over the other. `PROOF` is a checkout with proof/apps built.

  same_app.py APP [ROUNDS]     win32, winforms, wpf or winui
"""
import collections, ctypes, json, os, pathlib, random, sys, threading, time
import here, mcp
from order import Order, t, u
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10
WHY, CAME = "the person is in another window of this app", ("the person came to another window of this app", "A key of the person's came while the app had the keyboard")
u.SetProcessDPIAware()
def title(): text = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(u.GetForegroundWindow()), text, 99); return text.value
def click(x, y): u.SetCursorPos(x, y); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)

class Person(threading.Thread):
    """Types letters, some eleven a second, and never a z: that is the agent's. Notes each window that was in front meanwhile."""
    def __init__(self): super().__init__(daemon=True); self.typed, self.on, self.front = "", True, collections.Counter(); self.start()
    def run(self):
        while self.on:
            letter = "abcdefghijklmnopqrstuvwxy"[len(self.typed) % 25]; key = ord(letter.upper()); self.typed += letter
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0)
            for _ in range(10): self.front[title()] += 1; time.sleep(.006)
    def stop(self): self.on = False; self.join(); time.sleep(.2); return self

c = mcp.start(full=True); app = check.App(NAME); ours, theirs, wrong, table = f"Proof {NAME}", "Theirs", [], collections.defaultdict(collections.Counter)
box = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW(None, theirs)), ctypes.byref(box)); field = box.left + 90, box.top + (box.bottom - box.top) // 2
def into_theirs():
    """At the end of the field, wherever this toolkit draws it: the letters show whether it was met."""
    click(*field); time.sleep(.05); u.keybd_event(35, u.MapVirtualKeyW(35, 0), 1, 0); u.keybd_event(35, u.MapVirtualKeyW(35, 0), 3, 0); time.sleep(.2)
def switch_to(window):
    """As with Alt+Tab: while a step works no app may come forward by itself, and Alt says that this is the person. A click would wait until the app looks at
    what came before it."""
    u.keybd_event(0x12, 0x38, 0, 0); u.SetForegroundWindow(t.HWND(window)); u.keybd_event(0x12, 0x38, 2, 0)
def find_field():
    global field
    for y in range(box.top + 34, box.bottom - 8, 6):
        before = len(app.rows()); click(box.left + 60, y); time.sleep(.1); u.keybd_event(65, 0, 0, 0); u.keybd_event(65, 0, 2, 0); time.sleep(.15)
        if any(r["control"] == "Theirs" for r in app.rows()[before:]): field = box.left + 60, y; return
    sys.exit("the person's own field wasn't found: this shows nothing")
def shown(rows): return next((r["value"] for r in reversed(rows) if r["control"] == "Theirs"), "")
def arrived(before, after, typed):
    """Every letter once and in order, after what was there. The app notes the last 200."""
    return shown(after) == (shown(before) + typed)[-200:]

order = Order(u.FindWindowW(None, ours))
here.app_up("HandFixture", "form", here.OUT / "same-app-other.json"); time.sleep(1); other = here.ours["HandFixture"]
def lend():
    """The agent borrows the front for another app and gives it back. Then the person's own app is there by our doing, and it is as much theirs as before."""
    for _ in range(6):
        ok, out, _ = c.act(str(other.pid), ("front",))
        if ok: break
        time.sleep(1)
    time.sleep(.3); return "" if ok and title() == theirs else f"the front wasn't lent and given back, so this shows nothing: {title()} in front: {out[:300]}"

ON = False
def steps(n):
    """Name, steps, what the app has to have heard exactly once, and whether the step can do without the focus and so has to be done."""
    if NAME in ("win32", "winforms"): yield "three states", [("click", "Updates")], ("changed", "Updates", (n + 1) % 3), True
    global ON
    ON, plan = not ON, ("Team", "Enterprise", "Free")[n % 3]
    yield "type, after a loan", [("type", "Full name", f"Eda {n}")], ("changed", "Full name", f"Eda {n}"), True
    yield "cursor, after a loan", [("click", "Email")], None, False
    yield "type", [("type", "Full name", f"Ada {n}")], ("changed", "Full name", f"Ada {n}"), True
    yield "choose", [("choose", "Plan", plan)], ("changed", "Plan", plan), NAME not in ("wpf", "winui")  # a list they draw brings its window in front
    # WPF ticks it without a click of its own, so an app that waits for one hears nothing. That is so in front too, and has a mend of its own.
    yield "tick", [("click", "Newsletter")], None if NAME == "wpf" else ("changed", "Newsletter", ON), True
    yield "press", [("click", "Save")], ("saved", "Save", ...), True
    yield "menu", [("menu", "Actions > Refresh")], ("menu", "Actions > Refresh", ...), NAME in ("win32", "wpf")  # elsewhere an open menu takes every key of the app, or brings its window in front
    yield "a menu clicked", [("click", "Actions")], None, False
    if NAME != "win32": yield "a menu left open", [("type", "Email", f"ida{n}@example.com")], None, False  # it was opened before they came
    yield "row", [("click", f"Parcel {1001 + n % 4}")], ("selected", "Parcels", f"Parcel {1001 + n % 4}"), False
    yield "cursor", [("click", "Email")], None, False
    yield "type, key", [("type", "Email", f"ada{n}@example.com"), ("press", "z")], None, False
    yield "key", [("press", "z")], None, False  # after a step of its own in the other window, and they are back in theirs: it must not go there

try:
    find_field(); zs = 0
    for n in range(ROUNDS):
        took = {}
        for name, do, want, must in steps(n):
            took[name] = time.time()
            if name == "key": c.act(app.id, ("type", "Email", f"eve{n}@example.com"))
            if name == "a menu left open":
                order.leave(); there, shows = title(), c.act(app.id, ("click", "Actions"))[1]
                if "Refresh" not in shows: shows = c.act(app.id, ("click", "Actions"))[1]  # it was still open from the last round, and that shut it
                if there != "Else" or "Refresh" not in shows: wrong.append(f"{name}, round {n}: it wasn't open, or they weren't in their other window, so this shows nothing: {there} in front; {shows[:600]}")
            into_theirs(); unlent = lend() if "loan" in name else ""; unlaid = order.lay(u.FindWindowW(None, theirs)); past = app.rows(); before = len(past); person = Person(); time.sleep(.3); ok, out, ms = c.act(app.id, *do); time.sleep(.3); person.stop(); rows = app.rows()[before:]; moved = order.changed()
            heard = want and sum((r["what"], r["control"]) == want[:2] and want[2] in (..., r["value"]) for r in rows); whole = arrived(past, past + rows, person.typed); away = {w: k for w, k in person.front.items() if w != theirs}
            had, zs = zs, max([str(r["value"]).count("z") for r in rows if r["control"] == "Theirs"], default=zs); strays = max(0, zs - had)
            how = "refused" if WHY in out else "failed" if "FAILED" in out else "confirmed" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent"
            table[name][how, {None: "–", 0: "NO", 1: "yes"}.get(heard, f"{heard} times"), "yes" if whole else "NO", "yes" if away else "no"] += 1
            if strays: table[name + ", and the agent's key went into THEIR window"]["", "", "", ""] += strays
            bad = [w for w, so in {f"{strays} of the agent's keys went into the person's window": strays, f"keys astray: typed {person.typed}, there is {[r for r in rows if r['what'] in ('changed', 'key')][-3:]}": not whole, f"another window in front: {away}": away, unlaid: unlaid, unlent: unlent, moved: moved, "not refused with the reason, and it can't have been done": how == "failed",
                "refused, and it can do without the focus": must and how == "refused", f"the app heard it {heard} times": want and heard != (how != "refused")}.items() if so]
            if name.startswith("type") and "key" not in name and how != "refused" and "field was left" not in out: bad.append("the answer doesn't say that the app may still go by the old text")
            wrong += [f"{name}, round {n}: {w}: {out[:400]}" for w in bad]; took[name] = round(time.time() - took[name], 1)
        print(f"round {n}, seconds: {took}; {len(wrong)} wrong", flush=True)
    # They come there just as the agent works. Then a key can still go astray, and the answer has to say so.
    seed = random.randrange(1 << 30); when = random.Random(seed)
    for n in range(3 * ROUNDS):
        order.leave(); away = title(); past = app.rows(); before = len(past); got = {}
        agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("type", "Full name", f"Eve {n}"), ("click", "Email"))[1])); agent.start(); time.sleep(when.uniform(0, .5))
        into_theirs(); person = Person(); agent.join(); time.sleep(.5); person.stop(); rows, out = app.rows()[before:], got["out"]; whole = arrived(past, past + rows, person.typed); told = any(w in out for w in CAME)
        table["they come"]["it says so" if told else "refused" if WHY in out else "done", "–", "yes" if whole else "NO", "yes" if set(person.front) - {theirs} else "no"] += 1
        if away != "Else": wrong.append(f"they come, try {n}: they were in {away} and not in their other window, so this shows nothing")
        if not whole and not told: wrong.append(f"they come, try {n} of seed {seed}: keys astray, and the answer doesn't say so: {person.typed}, {rows[-3:]}: {out[:400]}")
    KEY = CAME[1]
    # In the agent's own window nothing is taken from them, and a dialog that comes and goes there is no key of theirs.
    for n in range(ROUNDS):
        r = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW(None, ours)), ctypes.byref(r)); click(r.left + 150, r.top + 12); time.sleep(.3); before = len(app.rows())
        for _ in range(6):
            ok, out, _ = c.act(app.id, ("click", "Rename…"), ("type", "New name", f"Ida {n}"), ("click", "Use this name"))
            if "Try again in a few seconds" not in out: break
            time.sleep(1)
        time.sleep(.4); named = [r["value"] for r in app.rows()[before:] if r["what"] == "renamed"]; told = KEY in out or KEY in c.look(app.id)[1]
        table["a dialog in the window they are in"]["it tells of a key" if told else "done" if ok else "refused", "yes" if named == [f"Ida {n}"] else "NO", "–", "–"] += 1
        if told or named != [f"Ida {n}"]: wrong.append(f"a dialog in the window they are in, round {n}: {'a key is told of that never was; ' * told}renamed to {named}: {out[:600]}")
    # One that opens while they type in the other window could come in front of them. So it isn't opened.
    for n in range(ROUNDS):
        into_theirs(); past = app.rows(); before = len(past); person = Person(); time.sleep(.3); out = c.act(app.id, ("click", "Rename…"))[1]; time.sleep(.5); person.stop(); rows = app.rows()[before:]
        opened = any(r["control"] == "Rename…" for r in rows); whole = arrived(past, past + rows, person.typed); away = {w: k for w, k in person.front.items() if w != theirs}
        table["a dialog"]["refused" if WHY in out else "sent", "yes" if opened else "NO", "yes" if whole else "NO", "yes" if away else "no"] += 1
        if opened or not whole or away or WHY not in out: wrong.append(f"a dialog, round {n}: opened {opened}, their keys whole {whole}, in front {away}: {out[:400]}")
        if opened: c.act(app.id, ("click", "Cancel"))
    # An app that is busy answers what it is asked, and looks at the press only later. They come in between. The second time the button has the focus already.
    for n in range(2 * ROUNDS if NAME == "win32" else 0):
        order.leave(); busy = "they come to an app that is busy" + (", pressed again" if n % 2 else ""); n % 2 and c.act(app.id, ("click", "Save")); time.sleep(.5); past = app.rows(); before = len(past); got = {}; agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("click", "Save"))[1]))
        u.PostMessageW(t.HWND(u.FindWindowW(None, ours)), 0x8000, 0, 0); agent.start(); end = time.time() + 5
        while not (waits := any(r["what"] == "a press waits" for r in app.rows()[before:])) and time.time() < end: time.sleep(.005)
        switch_to(u.FindWindowW(None, theirs)); time.sleep(.05); person = Person(); agent.join(); time.sleep(.5); person.stop(); there = title(); rows, out = app.rows()[before:], got["out"] + c.look(app.id)[1]; whole, told = arrived(past, past + rows, person.typed), KEY in out
        table[busy]["it says so" if told else "done", "–", "yes" if whole else "NO", "–"] += 1
        # They had been in "Else". The press, once the app looks at it, brings its own window over the one they came to. But a button that has the focus takes none.
        if not waits or there not in (ours, theirs) or whole != (n % 2 > 0): wrong.append(f"{busy}, try {n}: a press waited {waits}, {there} in front, their keys whole {whole}")
        elif told == whole: wrong.append(f"{busy}, try {n}: their keys whole {whole}, and the answer {'says otherwise' if told else 'says nothing'}: {person.typed}, {rows[-3:]}: {out[:400]}")
finally: order.close(); app.close(); other.kill(); mcp.stop()
print(f"\n### {NAME}: the person types in another window of the same app\n\n| Step | The answer | The app heard it | Every key of theirs arrived | Another window was in front | Times |\n|---|---|---|---|---|---|")
for name, of in table.items():
    for seen, k in of.items(): print(f"| {name} | " + " | ".join(seen) + f" | {k} |")
some = collections.Counter()  # three of each step are enough to read
for w in wrong:
    step = w.split(", round")[0].split(", try")[0]; some[step] += 1
    if some[step] < 4: print(f"FAIL {w}")
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
