"""What else a hand does with the mouse in the moment a menu opens over the person's window: another button, a drag, the
wheel, two clicks, a key held. Whatever thirdhand takes and sends again must come whole and in order, or not at all.
Used by toolkits.py; takes the mouse."""
import ctypes, time
from collections import Counter
import clicks, here, mcp
from clicks import MARK, Person, during, u
OURS = 0x33686E64  # the mark of what thirdhand sends
WHEEL, SPOT = (0x800, 120, "wheel", 0), lambda p, _: ((p[0] + p[2]) // 2, (p[1] + p[3]) // 2)
DOWN, UP, RIGHT, RIGHT_UP, MOVE = (2, 0, "down", 1), (4, 0, "up", 1), (8, 0, "down", 3), (0x10, 0, "up", 3), (1, 0, "", 0)
# What the hand does, and the key held with it.
HANDS = {"right button": ([RIGHT, RIGHT_UP], None), "drag": ([DOWN, MOVE, MOVE, MOVE, UP], None), "wheel": ([DOWN, WHEEL, UP], None), "two clicks": ([DOWN, UP, DOWN, UP], None),
         "both buttons": ([DOWN, RIGHT, RIGHT_UP, UP], None), "Shift": ([DOWN, UP], 0x10), "Control": ([DOWN, UP], 0x11), "Alt": ([DOWN, UP], 0x12)}
def does(parts, key=None, pause=0, hold=.05):
    def how(x, y):
        u.SetCursorPos(x, y); there = clicks.at(x, y)
        if key: u.keybd_event(key, 0, 0, 0)
        for flags, data, *_ in parts: u.mouse_event(flags, 12 if flags == 1 else 0, 0, data, MARK); time.sleep(pause)
        if key: time.sleep(hold); u.keybd_event(key, 0, 2, 0)
        return there
    return how
def mouse(person, since): return [r["value"] for r in list(person.said) if r["what"] == "mouse" and r["at"] >= since]
def pressed(): return [k for k in (1, 2, 4, 0x10, 0x11, 0x12) if u.GetAsyncKeyState(k) & 0x8000]
def amiss(got, parts, name):
    """What is wrong with what arrived. Clicks may be missing, but only whole ones."""
    want = [(what, b) for *_, what, b in parts if what]; have = [(w, b) for w, b, *_ in got if w != "double"]; rest, down = iter(want), set()
    if any(h not in rest for h in have): return "out of order, or more than was done"
    for what, b in have:
        if what == "down": down.add(b)
        elif what == "up" and b not in down: return "a release without its press"
        elif what == "up": down.discard(b)
    if down: return "a press without its release"
    if any(w == "double" for w, *_ in got) and name != "two clicks": return "a double click made of one"
    if name in ("Shift", "Control", "Alt") and any(w == "down" and name not in keys for w, _, keys, *_ in got): return "without the key that was held"
    return pressed() and f"still down: {pressed()}"
def noted(since):
    """The hook's own words since then. They are timed by the system's clock."""
    from_ = ctypes.windll.kernel32.GetTickCount64() - (time.time() - since) * 1000 - 20
    try: return [l for l in mcp.NOTES.read_text().splitlines() if int(l.split()[0]) >= from_]
    except OSError: return "nothing"
def refresh(agent, app): return lambda: agent.act(app, ("menu", "Actions > Refresh"))
def ran(app): return sum(r["what"] == "menu" for r in app.rows())
def whatever_the_mouse_does_stays_whole(app, agent):
    if app.name == "web": return True, ""  # its menu is part of the page
    person, wrong, lost, early, seen, again, late = Person(), [], [], 0, {}, 0, []; time.sleep(.5)
    try:
        for n in range(4 * len(HANDS)):
            name = list(HANDS)[n % len(HANDS)]; parts, key = HANDS[name]; hold = .05 if n < 2 * len(HANDS) else .2; time.sleep(.3)
            if not person.front(): continue
            before = ran(app); _, hit = during(person, app, lambda k: k != "SysShadow", SPOT, refresh(agent, app), does(parts, key, .03 * (n // len(HANDS) % 2), hold))
            if not hit: continue
            got = mouse(person, hit["since"]); seen[name] = seen.get(name, 0) + 1; again += any(g[3] == OURS for g in got); bad = amiss(got, parts, name)
            if bad: wrong.append(f"{name}: {bad}: {got}; what became of it: {noted(hit['since'])}")
            if ran(app) - before > 1: wrong.append(f"{name}: the command ran {ran(app) - before} times; {got}")
            late += [round((next(r["at"] for r in person.said if r["what"] == "mouse" and r["at"] >= hit["since"]) - hit["since"]) * 1000)] if got else []
            missing = sum(p[2] == "down" for p in parts) - sum(g[0] == "down" for g in got)
            # Let go before the click could be sent again: without its key it would mean something else, so it is dropped.
            if missing and key and hold < .1: early += 1
            elif missing: lost.append(f"{name}: {missing} of its presses; {hit}")
    finally: person.p.terminate()
    print(f"       clicked: {seen}, sent again in {again} tries; the first press arrived after {sorted(late)[len(late) // 2] if late else 0} ms, {max(late, default=0)} at most; {early} dropped because their key was let go within 50 ms", flush=True)
    # In Electron the menu always lies there for some milliseconds. None would mean that nothing was tested.
    if app.name == "electron" and not again: wrong.append("none was sent again")
    return clicks.told(app, lost, wrong)
def a_lost_release_comes_back(app, agent):
    """A press that was held back arrives as ours. If its release is then lost, whoever's fault it is, no button may stay
    down; and as long as the finger is on it, it does. Here the release is lost on purpose."""
    if app.name != "electron": return True, ""
    mcp.more = ["--loses-releases"]
    try: agent.__init__()
    finally: mcp.more = []
    person, wrong, tries = Person(), [], 0; time.sleep(.5)
    try:
        for n in range(16):
            hold = (.25, 1.2)[n % 2]
            if not person.front(): continue
            _, hit = during(person, app, lambda k: k != "SysShadow", SPOT, refresh(agent, app), does([DOWN, UP], None, hold))
            if not hit: continue
            time.sleep(.8); stuck = pressed(); rows = [(r["at"], *r["value"][:2], r["value"][3]) for r in list(person.said) if r["what"] == "mouse" and r["at"] >= hit["since"]]
            if stuck: u.mouse_event(4, 0, 0, 0, MARK)
            if not any(r[1] == "down" and r[3] == OURS for r in rows): continue  # it wasn't held back, so nothing is lost
            tries += 1; long = rows[-1][0] - rows[0][0]
            if stuck or [r[1] for r in rows] != ["down", "up"] or rows[-1][3] != OURS or long < hold - .2: wrong.append(f"held {hold} s: still down {stuck}, {rows}, {long:.2f} s; {noted(hit['since'])}")
    finally: person.p.terminate(); agent.__init__()
    print(f"       {tries} releases were lost", flush=True); return tries > 5 and not wrong, wrong or f"only {tries}"
def a_made_up_click_is_left_alone(app, agent):
    """A click that a program made up goes where Windows sends it, once and as it came, be that the menu."""
    if app.name != "electron": return True, ""
    mcp.more = ["--made-up-is-made-up"]
    try: agent.__init__()
    finally: mcp.more = []
    person, wrong, tries, marks = Person(), [], 0, []; time.sleep(.5)
    try:
        for _ in range(12):
            if not person.front(): continue
            _, hit = during(person, app, lambda k: k != "SysShadow", SPOT, refresh(agent, app))
            if not hit: continue
            got = mouse(person, hit["since"]); tries += 1
            marks += [g[3] for g in got]  # Windows doesn't always keep the sender's mark, but it makes up none
            if any(g[3] == OURS for g in got) or sum(g[0] == "down" for g in got) > 1: wrong.append(got)
    finally: person.p.terminate(); agent.__init__()
    print(f"       clicked: {tries} made-up clicks, marks {dict(Counter(marks))}", flush=True); time.sleep(.3); app.began = time.time(); return MARK in marks and not wrong, wrong or "none came"
def nothing_stays_taken(first, agent):
    """thirdhand is ended while it holds a click. Windows then drops its hook: the next click arrives, and no button stays down.
    The command may have run by then, so the agent hears that this isn't known."""
    if first.name != "electron": return True, ""
    k = ctypes.WinDLL("kernel32"); k.OpenProcess.restype = ctypes.c_void_p; person, wrong, held, tries = Person(), [], 0, 0; time.sleep(.5)
    import check; kept, check.OUT = check.OUT, check.OUT / "ended"; check.OUT.mkdir(exist_ok=True)  # the app that is open has its log open
    try:
        for _ in range(16):  # some don't count: a hosted machine's own programs come forward
            if tries == 8: break
            app = check.App("electron")  # the menu stays open in one whose thirdhand was ended
            if not person.front(): app.close(); continue
            ends = [ctypes.c_void_p(k.OpenProcess(1, False, p)) for p in here.pids("at-full") if p != agent.c.p.pid]
            def how(x, y):
                u.SetCursorPos(x, y); there = clicks.at(x, y); u.mouse_event(2, 0, 0, 0, MARK)
                for h in ends: k.TerminateProcess(h, 1)
                time.sleep(.05); u.mouse_event(4, 0, 0, 0, MARK); return there
            agent.PATIENCE = 2; (ok, said), hit = during(person, app, lambda k: k != "SysShadow", SPOT, refresh(agent, app), how)
            for h in ends: k.CloseHandle(h)
            if not hit: app.close(); agent.__init__(); continue
            if not ok and "isn't known whether this was done" not in said: wrong.append(f"the agent heard: {said}")
            tries += 1; held += not any(g[0] == "down" for g in mouse(person, hit["since"])); stuck, since = pressed(), time.time(); there = clicks.click(985, 685); time.sleep(.3)
            then = [(w, b) for w, b, *_ in mouse(person, since) if w != "double"]
            if stuck or pressed() or then != [("down", 1), ("up", 1)]: wrong.append(f"still down: {stuck} {pressed()}; the next click: {then}, made on {'the person’s window' if there == person.window else 'another, not theirs: ' + here.front_app()}")
            app.close(); agent.__init__()
    finally: check.OUT = kept; person.p.terminate(); del agent.PATIENCE; agent.__init__()
    print(f"       clicked: ended {tries} times, and {held} times the click hadn't been sent again", flush=True); time.sleep(.3); first.began = time.time(); return tries > 3 and not wrong, wrong or f"only {tries} tries"
