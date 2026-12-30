"""The person types in one window of an app while an agent works in another window of that same app. All windows of an app share one keyboard focus, so
whatever gives it to the agent's window takes what the person types along: into the agent's form, and it is saved there. Not one key may go astray, and
each step is heard by the app or refused with the reason. The person has windows of another app too, over and under the agent's, and the order of them all stays
as it is: putting back only the window they are in would leave the agent's over the other. `PROOF` is a checkout with proof/apps built.

  same_app.py APP [ROUNDS]     win32, winforms, wpf or winui
"""
import collections, ctypes, json, os, pathlib, random, re, sys, threading, time
import here, mcp
from order import Order, switch_to, t, u
from typist import Person, arrived, click, find_field, into, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10
# Why no key goes: by the rule in which window of an app one may. The sentences stand there.
OF_KEYS = re.findall(r'pub const (?:THEIRS|ELSEWHERE): &str =\s*"([^"]+)"', (PROOF / "crates/engine/src/claims.rs").read_text("utf8")); assert len(OF_KEYS) == 2
WHY, CAME = "the person is in another window of this app", ("the person came to another window of this app", "A key of the person's came while the app had the keyboard")
NOT_PRESSED, LOOK, CLASSIC = "Nothing was pressed. Text you typed", "look at what it saved", NAME in ("win32", "winforms")
c = mcp.start(full=True); app = check.App(NAME); ours, theirs, wrong, table = f"Proof {NAME}", "Theirs", [], collections.defaultdict(collections.Counter)
into_theirs = lambda: into(field)
def into_ours(): r = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW(None, ours)), ctypes.byref(r)); click(r.left + 150, r.top + 12); time.sleep(.3)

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
    """Name, steps, what the app has to have heard exactly once, and whether the step can do without the focus and so has to be done.
    NOT_PRESSED: it mustn't be done, as the app may not have taken the text before it yet."""
    if CLASSIC: yield "three states", [("click", "Updates")], ("changed", "Updates", (n + 1) % 3), True
    global ON
    ON, plan = not ON, ("Team", "Enterprise", "Free")[n % 3]
    yield "type, after a loan", [("type", "Full name", f"Eda {n}")], ("changed", "Full name", f"Eda {n}"), True
    yield "cursor, after a loan", [("click", "Email")], None, False
    yield "type", [("type", "Full name", f"Ada {n}")], ("changed", "Full name", f"Ada {n}"), True
    yield "choose", [("choose", "Plan", plan)], ("changed", "Plan", plan), NAME not in ("wpf", "winui")  # a list they draw brings its window in front
    if CLASSIC:
        yield "tick, after a text", [("click", "Newsletter")], ("changed", "Newsletter", ON), NOT_PRESSED
        yield "press, after a text", [("click", "Save")], ("saved", "Save", ...), NOT_PRESSED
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
    field = find_field(app); zs = 0
    for n in range(ROUNDS):
        took = {}
        for name, do, want, must in steps(n):
            took[name] = time.time()
            if name == "key": c.act(app.id, ("type", "Email", f"eve{n}@example.com"))
            if name == "a menu left open":
                order.leave(); there, shows = title(), c.act(app.id, ("click", "Actions"))[1]
                if "Refresh" not in shows: shows = c.act(app.id, ("click", "Actions"))[1]  # it was still open from the last round, and that shut it
                if there != "Else" or "Refresh" not in shows: wrong.append(f"{name}, round {n}: it wasn't open, or they weren't in their other window, so this shows nothing: {there} in front; {shows[:600]}")
            if CLASSIC and name in ("three states", "tick", "press"): order.leave(); c.act(app.id, ("click", "Save"))  # from another app Save takes what was typed, so here no text is before it
            into_theirs(); unlent = lend() if "loan" in name else ""; unlaid = order.lay(u.FindWindowW(None, theirs)); past = app.rows(); before = len(past); person = Person(); time.sleep(.3); ok, out, ms = c.act(app.id, *do); time.sleep(.3); person.stop(); rows = app.rows()[before:]; moved = order.changed()
            heard = want and sum((r["what"], r["control"]) == want[:2] and want[2] in (..., r["value"]) for r in rows); whole = arrived(past, past + rows, person.typed); away = {w: k for w, k in person.front.items() if w != theirs}
            had, zs = zs, max([str(r["value"]).count("z") for r in rows if r["control"] == "Theirs"], default=zs); strays = max(0, zs - had)
            presses = name in ("key", "type, key"); how = "not pressed" if NOT_PRESSED in out else "refused" if WHY in out or presses and any(why in out for why in OF_KEYS) else "failed" if "FAILED" in out else "confirmed" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent"
            table[name][how, {None: "–", 0: "NO", 1: "yes"}.get(heard, f"{heard} times"), "yes" if whole else "NO", "yes" if away else "no"] += 1
            if strays: table[name + ", and the agent's key went into THEIR window"]["", "", "", ""] += strays
            bad = [w for w, so in {f"{strays} of the agent's keys went into the person's window": strays, f"keys astray: typed {person.typed}, there is {[r for r in rows if r['what'] in ('changed', 'key')][-3:]}": not whole, f"another window in front: {away}": away, unlaid: unlaid, unlent: unlent, moved: moved, "not refused with the reason, and it can't have been done": how == "failed", "a key that isn't refused for the window they are in": presses and how != "refused",
                "refused, and it can do without the focus": must is True and how == "refused", "not pressed, and no text was before it" if how == "not pressed" else "pressed, and the app may not have the text": (how == "not pressed") != (must == NOT_PRESSED),
                f"the app heard it {heard} times": want and heard != (how not in ("refused", "not pressed"))}.items() if so]
            if name.startswith("type") and "key" not in name and how != "refused" and "field was left" not in out: bad.append("the answer doesn't say that the app may still go by the old text")
            wrong += [f"{name}, round {n}: {w}: {out[:400]}" for w in bad]; took[name] = round(time.time() - took[name], 1)
        print(f"round {n}, seconds: {took}; {len(wrong)} wrong", flush=True)
    # They come there just as the agent works. Then a key can still go astray, and the answer has to say so.
    seed = random.randrange(1 << 30); when = random.Random(seed)
    for n in range(3 * ROUNDS):
        order.leave(); away = title(); past = app.rows(); before = len(past); got = {}
        agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("type", "Full name", f"Eve {n}"), ("click", "Email"))[1])); agent.start(); time.sleep(when.uniform(0, .5))
        into_theirs(); person = Person(app.process.pid); agent.join(); time.sleep(.5); person.stop(); rows, out = app.rows()[before:], got["out"]; whole = arrived(past, past + rows, person.typed); told = any(w in out for w in CAME)
        table["they come"]["it says so" if told else "refused" if WHY in out else "done", "–", "yes" if whole else "NO", "yes" if set(person.front) - {theirs} else "no"] += 1
        if away != "Else": wrong.append(f"they come, try {n}: they were in {away} and not in their other window, so this shows nothing")
        if not whole and not told: wrong.append(f"they come, try {n} of seed {seed}: keys astray, and the answer doesn't say so: {person.typed}, {rows[-3:]}: {out[:400]}\n     in front, from ms, as which letter went: {person.saw}")
    KEY = CAME[1]
    # In the agent's own window nothing is taken from them, and a dialog that comes and goes there is no key of theirs.
    for n in range(ROUNDS):
        into_ours(); there = title(); before = len(app.rows())
        for _ in range(6):
            ok, out, _ = c.act(app.id, ("click", "Rename…"), ("type", "New name", f"Ida {n}"), ("click", "Use this name"))
            if "Try again in a few seconds" not in out: break
            time.sleep(1)
        time.sleep(.4); named = [r["value"] for r in app.rows()[before:] if r["what"] == "renamed"]; told = KEY in out or KEY in c.look(app.id)[1]
        table["a dialog in the window they are in"]["it tells of a key" if told else "done" if ok else "refused", "yes" if named == [f"Ida {n}"] else "NO", "–", "–"] += 1
        if there != ours or told or named != [f"Ida {n}"]: wrong.append(f"a dialog in the window they are in, round {n}: {there} was in front; {'a key is told of that never was; ' * told}renamed to {named}: {out[:600]}")
    # In Win32 this one comes without the front: its window stays there, switched off, and still gets what they type. So the dialog gets no focus. Its buttons are
    # pressed without, the app can save the old text, and the agent is told. Not if the window in front isn't its own, or is still on, nor once they are in
    # another. They have the cursor in a field, and type letters and spaces all the while. Nobody but them opens another dialog, and it comes by itself here.
    handle = lambda of: t.HWND(u.FindWindowW(None, of)); email = t.HWND(u.GetDlgItem(handle(ours), 102)); on = lambda: u.EnableWindow(handle(ours), True); off = lambda: (into_theirs(), u.EnableWindow(handle(theirs), False))
    drawn = lambda: u.SendMessageW(t.HWND(u.FindWindowExW(handle("Rename"), None, "Button", "Use this name")), 0xF4, 0xB, 0)  # the kind that its app draws goes by the mouse alone
    for n in range(min(ROUNDS, 3) if NAME == "win32" else 0):  # ten rounds were right on both systems, and the job has 18 minutes
        for row, (comes, button, front, says) in {"Save": (int, "Use this name", ours, LOOK), "Cancel": (int, "Cancel", ours, LOOK), "Save, drawn by the app": (drawn, "Use this name", ours, WHY), "a window that is off, but not its own": (off, "Use this name", theirs, NOT_PRESSED),
                "its window is still on": (on, "Use this name", ours, NOT_PRESSED), "they went to another": (into_theirs, "Use this name", theirs, NOT_PRESSED)}.items():
            into_ours(); u.SendMessageW(email, 12, 0, ""); r = t.RECT(); u.GetWindowRect(email, ctypes.byref(r)); click(r.left + 60, r.top + 12); time.sleep(.2); u.PostMessageW(handle(ours), 0x111, 107, 0); time.sleep(.3); shows = c.look(app.id)[1]
            comes(); time.sleep(.2); was, past = title(), app.rows(); person = Person(letters="ab cd efg h "); time.sleep(.3); wrote = c.act(app.id, ("type", "New name", "Uwe"))[1]; out = c.act(app.id, ("click", button))[1]; time.sleep(.4); person.stop(); fronts = {was, *person.front, title()}; u.EnableWindow(handle(theirs), True)
            rows = [(r["what"], r["control"], r["value"]) for r in app.rows()[len(past):]]; closed = [r for r in rows if r[:2] in (("renamed", "New name"), ("pressed", "Cancel"))]; texts = {r[2] for r in rows if r[:2] in (("changed", "New name"), ("renamed", "New name"))}
            whole = next((v for w, of, v in reversed(rows) if (w, of) == ("changed", "Email")), "") == person.typed if front == ours else arrived(past, app.rows(), person.typed); old = ("kept", "New name", "") in rows
            table["a dialog without the front, " + row]["not pressed" if NOT_PRESSED in out else "refused" if WHY in out else "pressed, and told to look" if LOOK in out else "pressed", "yes" if closed else "NO", "yes" if whole else "NO", "yes" if fronts != {front} else "no"] += 1
            for w, so in {"it didn't open": 'dialog "Rename"' not in shows, f"in front: {fronts}": fronts != {front}, "pressed or not, against the rule": bool(closed) != (says == LOOK), "the agent isn't told why, or to look": says not in out, "called confirmed": "confirmed: click" in out, f"the name isn't the agent's: {texts}": texts != {"Uwe"},
                f"keys astray: they typed {person.typed!r}": not whole or len(person.typed) < 12, "it opened again": ("pressed", "Rename…", None) in rows, "the field was left, so this shows nothing of an old text": row == "Save" and not old}.items():
                if so: wrong.append(f"a dialog without the front, {row}, round {n}: {w}: {rows[-9:]}: {wrote[:200]}\n{out[:400]}")
            if not closed: order.leave(); c.act(app.id, ("click", "Cancel"))
    # One that opens while they type in the other window could come in front of them. So it isn't opened.
    for n in range(ROUNDS):
        into_theirs(); past = app.rows(); before = len(past); person = Person(); time.sleep(.3); out = c.act(app.id, ("click", "Rename…"))[1]; time.sleep(.5); person.stop(); rows = app.rows()[before:]
        opened = any(r["control"] == "Rename…" for r in rows); whole = arrived(past, past + rows, person.typed); away = {w: k for w, k in person.front.items() if w != theirs}
        table["a dialog"]["refused" if WHY in out else "sent", "yes" if opened else "NO", "yes" if whole else "NO", "yes" if away else "no"] += 1
        if opened or not whole or away or WHY not in out: wrong.append(f"a dialog, round {n}: opened {opened}, their keys whole {whole}, in front {away}: {out[:400]}")
        if opened: c.act(app.id, ("click", "Cancel"))
    # An app that is busy answers what it is asked, and looks at the press only later. They come in between. The second time the button has the focus already.
    for n in range(2 * ROUNDS if NAME == "win32" else 0):
        order.leave(); busy = "they come to an app that is busy" + (", pressed again" if n % 2 else ""); n % 2 and c.act(app.id, ("click", "Save")); time.sleep(.5); past = app.rows(); got = {}; agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("click", "Save"))[1]))
        u.PostMessageW(t.HWND(u.FindWindowW(None, ours)), 0x8000, 0, 0); time.sleep(.05); agent.start(); time.sleep(.5)
        switch_to(u.FindWindowW(None, theirs)); came = time.time() * 1e6; time.sleep(.05); person = Person(); agent.join(); time.sleep(.5); app.told("saved", seconds=5); person.stop(); there = title(); rows, out = app.rows()[len(past):], got["out"] + c.look(app.id)[1]; whole, told = arrived(past, past + rows, person.typed), KEY in out
        table[busy]["it says so" if told else "done", "–", "yes" if whole else "NO", "–"] += 1
        # They had been in "Else". The press may not bring its own window over the one they came to.
        saved = [r["at"] > came for r in rows if r["what"] == "saved"]
        for w, so in {f"it was saved {len(saved)} times, after they came: {saved}": saved != [True], f"{there} in front": there != theirs, f"keys astray: typed {person.typed}": not whole, "it tells of a key that never went there": told}.items():
            if so: wrong.append(f"{busy}, try {n}: {w}: {out[:400]}")
finally: order.close(); app.close(); other.kill(); mcp.stop()
print(f"\n### {NAME}: the person types in another window of the same app\n\n| Step | The answer | The app heard it | Every key of theirs arrived | Another window was in front | Times |\n|---|---|---|---|---|---|")
for name, of in table.items():
    for seen, k in of.items(): print(f"| {name} | " + " | ".join(seen) + f" | {k} |")
some = collections.Counter()  # three of each step are enough to read
for w in wrong:
    step = w.split(", round")[0].split(", try")[0]; some[step] += 1
    if some[step] < 4: print(f"FAIL {w}")
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
