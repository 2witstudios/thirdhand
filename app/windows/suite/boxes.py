"""An app asks "Delete these files?" in a message box of the system's while it is told that a box is ticked. An agent has to see the question soon, press its
answer once, and go on after. If the person answers it first, no press of the agent's lands anywhere, nor while another box lies over it, and what they
type in another window of the app all arrives there. And a plain "Yes" is asked about as what it does. The
app's own record decides. `PROOF` is a checkout with proof/apps built.  usage: boxes.py APP...
"""
import ctypes, json, os, pathlib, random, re, subprocess, sys, threading, time
import here, mcp
from order import EACH, Order, switch_to, t, u
from typist import Person, arrived, click, find_field, into, shown, title, under
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ["PROOF_ASKS"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
u.GetDlgItem.restype = u.GetShellWindow.restype = t.HWND
ROUNDS, RACES, SOON = 4, 6, 3000
SHOWN = re.compile(r'dialog "Check"\n \[e\d+\] button "Yes"\n \[(e\d+)\] button "No"\n \[e\d+\] button "Help"\n text "Delete these files\?"')
wrong, KEY = [], "A key of the person's came while the app had the keyboard"
def says(name, bad, out): wrong.extend(f"{name}: {w}: {out}" for w, so in bad.items() if so)
def answers_no():
    """The person: comes to the box and clicks on No."""
    box = u.FindWindowW("#32770", "Check"); switch_to(box); time.sleep(.1); r = t.RECT(); u.GetWindowRect(t.HWND(u.GetDlgItem(t.HWND(box), 7)), ctypes.byref(r))
    u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
def looks(kind="#32770", title="Check"):
    """The person comes to the box, answers nothing and goes to the desktop. Then no window of the app is its active one."""
    switch_to(u.FindWindowW(kind, title)); time.sleep(.3); switch_to(u.GetShellWindow()); time.sleep(.3)
def field_was(past, rows, front):
    """Of a round with keys astray: their field before and after, all the app wrote down meanwhile, and who was in front while they typed."""
    return f"their field before ...{shown(past)[-30:]!r}, after ...{shown(rows)[-30:]!r}, in front {dict(front)}, the app's record {[(x.get('control'), x.get('what'), str(x.get('value'))[-12:]) for x in rows[len(past):]][-14:]}"
def left_a_field(c, app):
    """The app looks at "Date" as it is left, and then Save may not go through: behind the box it asks in, behind a dialog of its own, or once it has switched Save off. A box holds
    whoever takes the focus until it is closed."""
    saved = lambda since: [r for r in app.rows()[since:] if r["what"] == "saved"]
    for date, sees, closes in (("ask", "That is no date.", "OK"), ("own", 'dialog "Rename"', "Cancel"), ("off", "disabled", None)):
        c.act(app.id, ("type", "Date", date)); before = len(app.rows()); ok, out, ms = c.act(app.id, ("click", "Save")); time.sleep(.5); now = c.look(app.id)[1]; print(f"left with {date!r}: {ms} ms, done {ok}, saved {len(saved(before))} times, told: {out[:240]!r}", flush=True)
        says(f"win32, a field left with {date!r}", {"it was saved all the same": saved(before), f"it took {ms} ms": ms > SOON, f"the agent isn't told of {sees!r}": sees not in out + now}, out[:500])
        if closes: c.act(app.id, ("click", closes)); time.sleep(.3)
        c.act(app.id, ("type", "Date", "today")); before = len(app.rows()); c.act(app.id, ("click", "Newsletter"), ("click", "Save")); time.sleep(.5); says(f"win32, after {date!r}", {f"saved {len(saved(before))} times": len(saved(before)) != 1}, c.look(app.id)[1][:500])
    before = len(app.rows()); c.act(app.id, ("click", "More")); time.sleep(.5); got = [r["what"] for r in app.rows()[before:] if r["control"] == "More"]; says("win32, a button that goes by the mouse", {f"it heard {got}": got != ["pressed"]}, "")
def middle(window): r = t.RECT(); u.GetWindowRect(t.HWND(window), ctypes.byref(r)); return (r.left + r.right) // 2, (r.top + r.bottom) // 2
def fields(main):
    """Its fields for text, by their windows, and what is in each."""
    found, text = {}, ctypes.create_unicode_buffer(99)
    @EACH
    def each(h, _):
        u.GetClassNameW(t.HWND(h), text, 99)
        if "EDIT" in text.value.upper() and u.IsWindowVisible(t.HWND(h)): u.SendMessageW(t.HWND(h), 13, 99, text); found[h] = text.value
        return True
    u.EnumChildWindows(t.HWND(main), each, 0); return found
def box_of(field): end = time.time() + 2; return next((b for b in iter(lambda: u.FindWindowW("#32770", field) or time.sleep(.01), 0) if b or time.time() > end), None)
def they_answer(c, name):
    """The box that a field asks in as it is left holds whoever took the focus from it: a thread of ours, which is joined to what the app gets from the mouse and the keyboard until then.
    The person can answer it all the same, as fast as one that they brought up themselves, and what they type next arrives. And how they laid the windows meanwhile stays so."""
    os.environ["PROOF_BESIDE"] = "1"; app = check.App(name); del os.environ["PROOF_BESIDE"]; took, main, order = {True: [], False: []}, None, None
    step = ("click", "Save") if name == "win32" else ("type", "Email", "late")  # its buttons take the focus themselves
    put = lambda text: u.SendMessageW(t.HWND(date), 12, 0, ctypes.c_wchar_p(text))
    try:
        theirs = find_field(app)
        for n in range(20):
            ours, mouse = n % 2 == 0, n % 4 < 2; switch_to(u.GetShellWindow()); time.sleep(.3); before, out = len(app.rows()), ""
            if ours: c.act(app.id, ("type", "Date", "ask")); out = c.act(app.id, step)[1]
            elif main: put("ask"); switch_to(main); time.sleep(.2); click(*middle(date)); time.sleep(.2); click(*middle(next(f for f in fields(main) if f != date)))
            box = box_of("Date"); time.sleep(.3); how = f"{name}, they answer {'the box of a step' if ours else 'their own'}, {'with the mouse' if mouse else 'with Return'}, round {n}"
            if not box or not u.IsWindow(t.HWND(box)): says(how, {"no box, so this shows nothing": True}, out[:400]); continue
            if not main: main = u.GetWindow(t.HWND(box), 4); date = next(f for f, text in fields(main).items() if text == "ask")
            spot = middle(u.GetDlgItem(t.HWND(box), 2) or u.GetDlgItem(t.HWND(box), 1)); lies = under(*spot)[0]
            if not mouse or lies != "Date": switch_to(box); time.sleep(.2)
            front, began = title(), time.perf_counter()
            if mouse: click(*spot)
            else: u.keybd_event(13, u.MapVirtualKeyW(13, 0), 0, 0); u.keybd_event(13, u.MapVirtualKeyW(13, 0), 2, 0)
            while u.IsWindow(t.HWND(box)) and time.perf_counter() - began < 5: time.sleep(.001)
            ms = round((time.perf_counter() - began) * 1000); gone = not u.IsWindow(t.HWND(box)); gone and took[ours].append(ms); put("today"); time.sleep(.3); again = u.FindWindowW("#32770", "Date")
            past = app.rows(); into(theirs); person = Person(); time.sleep(.5); person.stop(); rows = app.rows(); whole = arrived(past, rows, person.typed); other = [r["what"] for r in rows[before:] if r["what"] in ("saved", "pressed") or r["control"] == "Email" and r["what"] == "changed"]
            print(f"{how}: gone {gone} after {ms} ms, over it lay {lies!r}, in front was {front!r}; then {len(person.typed)} keys, whole {whole}, in front {dict(person.front)}", flush=True)
            says(how, {f"it is still there after {ms} ms": not gone, "it came once more": again, f"keys astray: {person.typed}; {field_was(past, rows, person.front)}": not whole, f"the app also heard {other}": other}, out[:400])
        says(f"{name}, they answer", {f"the box of a step is slower to go: {took}": not took[True] or not took[False] or max(took[True]) > max(took[False]) + 100}, "")
        if name != "win32" or not main: return
        # They look at the box and go to another window. Once the agent has closed the box, the app's window lies where they left it.
        order = Order(main); order.names = {order.other: "Else", main: "the agent's", order.third: "Third"}
        for n in range(3):
            switch_to(u.GetShellWindow()); time.sleep(.3); above = 0
            for h in order.names: u.SetWindowPos(t.HWND(h), t.HWND(above), 0, 0, 0, 0, 0x13); above = h
            c.act(app.id, ("type", "Date", "ask"), step); box = box_of("Date"); was = order.now(); switch_to(box); time.sleep(.3); click(*middle(order.third)); time.sleep(.5); left = order.now(); ok, out, _ = c.act(app.id, ("click", "OK")); time.sleep(.5); put("today"); now = order.now(); print(f"they looked at it and left, {n}: {was}, then {left}, and once it is closed {now}", flush=True)
            says(f"win32, they looked at the box and left, {n}", {"no box, or they laid nothing otherwise, so this shows nothing": not box or left != ["Third", "the agent's", "Else"] or was == left, f"the windows were laid otherwise: {now}": now != left}, out[:300])
    finally:
        app.close()
        if order: order.close()
said = lambda app: [r["value"] for r in app.rows() if r["what"] == "said"]

c = mcp.start(full=True); print("| App | Tick, ms | Its answer shows the question | A look, ms | The answer pressed, ms | The app got | The next step, ms |\n|---|---|---|---|---|---|---|", flush=True)
try:
    for name in sys.argv[1:]:
        for n in range(ROUNDS):
            app = check.App(name); person = subprocess.Popen([here.WITNESS, "60", "0.2", "0.2"], stdout=subprocess.PIPE, text=True); person.stdout.readline(); app.began = time.time()
            try:
                time.sleep(.3); say = ("Yes", "No")[n % 2]; ticked, seen, tick = c.act(app.id, ("click", "Ask")); _, look, looked = c.look(app.id)
                _, pressed, press = c.act(app.id, ("click", say)); app.told("said"); ok, out, after = c.act(app.id, ("type", "Email", "ada@example.com")); came = [m for m in app.fronts(app.began) if "witness" not in m]
                print(f"| {name} | {tick} | {'yes' if SHOWN.search(seen) else 'NO'} | {looked} | {press} | {said(app)} | {after} |", flush=True)
                says(f"{name}, round {n}", {f"asked {(asked := sum(r['what'] == 'asked' for r in app.rows()))} times": asked != 1, "the tick's answer doesn't show the question": not SHOWN.search(seen), "a look doesn't show it once": len(SHOWN.findall(look)) != 1 or look.count("Delete these files?") != 1,
                    f"the app got {said(app)}, and {say} was pressed": said(app) != [say], "the next step failed": not ok or not app.told("changed", "ada@example.com"), "too slow": max(tick, looked, press, after) > SOON, "its box is still shown": 'dialog "Check"' in out, f"came in front: {came}": came}, f"{seen[:400]} // {look[:400]} // {pressed[:300]} // {out[:300]}")
            finally: person.kill(); app.close()
        # The person answers it themselves, before the agent does or at the same moment. One of the two is heard, and nothing else is pressed.
        seed = random.randrange(1 << 30); when = random.Random(seed); app = check.App(name)
        try:
            for n in range(RACES + 1):
                before = len(app.rows()); left = n == RACES  # the last time they only look, and the agent's answer counts
                if n: c.act(app.id, ("click", "Ask"))  # the mark goes, and nothing is asked
                seen = c.act(app.id, ("click", "Ask"))[1]; yes = re.search(r'\[(e\d+)\] button "Yes"', seen)
                if not yes: says(f"{name}, race {n}", {"no question, so this shows nothing": True}, seen[:400]); continue
                them = threading.Thread(target=looks if left else answers_no); them.start(); them.join() if n < 2 or left else time.sleep(when.uniform(0, .3)); time.sleep(.3 * (n < 2))
                ok, out, _ = c.act(app.id, ("click", yes[1])); them.join(); time.sleep(.5); rows = app.rows()[before:]; got = [r["value"] for r in rows if r["what"] == "said"]; print(f"race {n}: {got}, the agent was told: {out.splitlines()[1][:160] if len(out.splitlines()) > 1 else out[:160]}", flush=True)
                says(f"{name}, race {n} of seed {seed}", {f"the box got {got}": len(got) != 1, "the agent's came after theirs": n < 2 and (got != ["No"] or ok), "they left, and the agent's press did nothing": left and got != ["Yes"], "something else was pressed": any(r["what"] in ("saved", "pressed", "deleted", "changed", "selected", "menu", "cleared") for r in rows)}, f"{out[:300]} {rows[-3:]}")
        finally: app.close()
        # With another box over it, nobody can answer the first one, and so the agent can't either. Once that is closed it can.
        app = check.App(name)
        try:
            seen = c.act(app.id, ("click", "Ask"))[1]; yes = re.search(r'\[(e\d+)\] button "Yes"', seen); under = u.FindWindowW("#32770", "Check"); over = threading.Thread(target=lambda: u.MessageBoxW(t.HWND(under), "One more thing", "Over", 0)); over.start(); time.sleep(.5)
            ok, out, _ = c.act(app.id, ("click", yes[1] if yes else "Yes")); early = said(app); off = u.IsWindowEnabled(t.HWND(under)); u.PostMessageW(t.HWND(u.FindWindowW("#32770", "Over")), 0x111, 2, None); over.join(5); time.sleep(.3); after = c.act(app.id, ("click", "Yes"))[1]; app.told("said")
            print(f"another over it: {early}, the agent was told: {out[:200]!r}; then {said(app)}", flush=True)
            says(f"{name}, with another over it", {"it wasn't disabled, so this shows nothing": not under or off, f"it was answered: {early}": ok or early, f"after that the app got {said(app)}": said(app) != ["Yes"]}, f"{out[:300]} // {after[:300]}")
        finally: app.close()
        # The person types in another window of the same app all the while. Neither the press nor the box's end may take one key of theirs.
        os.environ["PROOF_BESIDE"] = "1"; app = check.App(name); del os.environ["PROOF_BESIDE"]
        try:
            field = find_field(app)
            for n in range(ROUNDS):
                switch_to(u.GetShellWindow()); time.sleep(.3)
                if n: c.act(app.id, ("click", "Ask"))
                seen = c.act(app.id, ("click", "Ask"))[1]; into(field); past = app.rows(); person = Person(); time.sleep(.3); ok, out, _ = c.act(app.id, ("click", "Yes")); time.sleep(.5); person.stop(); rows = app.rows()[len(past):]; got = [r["value"] for r in rows if r["what"] == "said"]; whole = arrived(past, past + rows, person.typed); away = set(person.front) - {"Theirs"}
                print(f"beside, {n}: {got}, {len(person.typed)} keys, whole {whole}, in front {dict(person.front)}", flush=True)
                says(f"{name}, beside, round {n}", {"no question, so this shows nothing": not SHOWN.search(seen), f"the box got {got}": got != ["Yes"], f"keys astray: {person.typed}; {field_was(past, past + rows, person.front)}": not whole, f"in front: {away}": away}, f"{out[:300]} {rows[-3:]}")
            # They come a tenth of a second after the question is up. The tick was heard by then, so none of their keys went to the agent's window, and nobody is told so.
            for n in range(ROUNDS):
                switch_to(u.GetShellWindow()); time.sleep(.3); c.act(app.id, ("click", "Ask")); past = app.rows(); typed = []
                def comes():
                    end = time.time() + 5
                    while not u.FindWindowW("#32770", "Check") and time.time() < end: time.sleep(.001)
                    time.sleep(.1); into(field); person = Person(); time.sleep(.4); typed.append(person.stop())
                them = threading.Thread(target=comes); them.start(); out = c.act(app.id, ("click", "Ask"))[1]; them.join(); out += c.look(app.id)[1]; now = app.rows(); whole = arrived(past, now, typed[0].typed); c.act(app.id, ("click", "Yes"))
                print(f"just after it came, {n}: {len(typed[0].typed)} keys, whole {whole}, in front {dict(typed[0].front)}, told of a key {KEY in out}", flush=True)
                says(f"{name}, just after it came, round {n}", {"no question, so this shows nothing": not SHOWN.search(out), f"keys astray: {typed[0].typed}; {field_was(past, now, typed[0].front)}": not whole, "it tells of a key that never went there": KEY in out}, out[:500])
        finally: app.close()
        # The same with a dialog of the app's own. And what a classic field tells only when it is left is told before Save hears of its press.
        app = check.App(name)
        try:
            for n in range(ROUNDS if name != "winui" else 0):  # there it is no window of its own
                before = len(app.rows()); c.act(app.id, ("click", "Rename…")); there = u.FindWindowW(None, "Rename"); looks(None, "Rename"); ok, out, _ = c.act(app.id, ("type", "New name", f"Ada {n}"), ("click", "Use this name")); time.sleep(.5); got = [r["value"] for r in app.rows()[before:] if r["what"] == "renamed"]
                print(f"a dialog they left, {n}: {got}", flush=True); says(f"{name}, a dialog they left, {n}", {"no dialog, so this shows nothing": not there, f"it got {got}": got != [f"Ada {n}"]}, out[:300])
            if name == "win32":
                left_a_field(c, app)
                before = len(app.rows()); c.act(app.id, ("type", "Email", "ada@example.com"), ("click", "Save")); time.sleep(.5); got = [r["what"] for r in app.rows()[before:] if r["what"] in ("left", "saved")]; says(f"{name}, a field that is left", {f"the app heard {got}": got != ["left", "saved"]}, "")
        finally: app.close()
        if name in ("win32", "winforms"): they_answer(c, name)
    # Asked about, "Yes" is called what it does there, by the title and the text of its box. Nobody answers here, so it isn't pressed.
    for name in sys.argv[1:]:
        c = mcp.start(full=True); app = check.App(name)
        try:
            c.act(app.id, ("click", "Ask")); box = u.FindWindowW("#32770", "Check"); c = mcp.start(asks=True)
            ok, out, _ = c.act(app.id, ("click", "Yes")); print("asked:", out[:500], flush=True)
            says(f"{name}, at Ask", {"no question, so this shows nothing": not box, "pressed unasked": ok or said(app), "the question doesn't speak of deleting": not re.search("asked: .*delete", out, re.I)}, out[:500])
        finally: app.close()
finally: mcp.stop()
for w in wrong[:12]: print("FAIL", w)
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
