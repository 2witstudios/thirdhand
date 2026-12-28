"""The round that guards the new thirdhand: it fills in forms behind somebody who types, and nothing of theirs may ever have been in the app, or be missing from their own window.

  clean.py PERSONS             persons 1 to PERSONS, on a hosted Mac
  clean.py PERSONS --planted   the same, but in the first form the app is given the front until a key of the person's is in Email, and that is put right again.
                               It must come out red for that: a round that can't fail shows nothing
  clean.py check               only the verdict, tried with made-up runs. Anywhere

Red too: a form that comes out wrong, and a round that shows nothing, because a run is missing or the person hardly typed. A program that doesn't start ends it.
Said, and not red: that nobody knows whether a run was clean. A key was lost to the open list then, and the app's record doesn't have those. It is never called clean.
"""
import json, sys, time
from jobs import CLEAN, DIRTY, UNKNOWN, dirt, missing, state

JOBS = ("form, native", "form, page")
# Known to come out wrong, and in what words. Wrong in any other way is red, and so is right: then its line here has to go.
EXEMPT = {"form, page": "this list can't be read without opening it"}  # thirdhand can't choose in a page's own <select> yet
# Some 70 keys are pressed in a run. While three persons' forms are filled in it is 43 in a page and 69 in the app, in the middle of 20,000 draws of
# the witness's plan at the times of run 52202600637, and hardly ever under 23. Far fewer, and nobody was there to be disturbed.
KEYS, MEANWHILE = 40, 10

def verdict(runs, persons):
    """What is wrong with the round, in words. Nothing if it is green."""
    bad = []
    for job in JOBS:
        mine = [r for r in runs if r["job"] == job]
        if sorted(r["run"] for r in mine) != list(range(1, persons + 1)): bad.append(f"{job}: asked for persons 1 to {persons}, and ran {[r['run'] for r in mine]}: this shows nothing")
        meanwhile = sum(r["person"]["typed"].get(job, 0) for r in mine)
        if meanwhile < MEANWHILE: bad.append(f"{job}: {meanwhile} keys were pressed while it was filled in, and {MEANWHILE} are needed: this shows nothing")
        for r in mine:
            who, known = f"{job}, person {r['run']}", EXEMPT.get(job)
            if r["person"]["did"]["keys"] < KEYS: bad.append(f"{who}: only {r['person']['did']['keys']} keys were pressed in all, and {KEYS} are needed: this shows nothing")
            if state(r) == DIRTY: bad.append(f"{who}: NOT CLEAN: {found(r)}")
            if r["right"] and known: bad.append(f"{who}: it came out right. Remove the exemption: EXEMPT in proof/rivals/clean.py")
            if not r["right"] and not (known and known in r["answer"]): bad.append(f"{who}: WRONG{', and not for the reason it is exempt for' * bool(known)}: {r['answer'][-600:]!r}")
    return bad

def found(r):
    """What makes it not clean: what is missing from the person's window, and what was in the app: each key and each change once, by name, and how many rows of the mouse. A drag has many, and hid the letter in run 52209521149."""
    gone = missing(r["person"]); rows = [(x["what"], x["control"], x["value"]) for x in sorted(dirt(r), key=lambda x: x["at"])]; mouse = sum(what in ("mouse", "scroll") for what, _, _ in rows)
    return [f"missing: {', '.join(gone[:6])}{f' and {len(gone) - 6} more' * (len(gone) > 6)}"] * bool(gone) + [x for i, x in enumerate(rows) if x[0] not in ("mouse", "scroll") and x not in rows[:i]][:8] + [f"{mouse} rows of the mouse"] * bool(mouse)

def openings(runs):
    """How much the round can say of the app's list. A clean one in which nobody pressed a key as the list was open was only quiet."""
    all_ = [o for r in runs for o in r["person"]["openings"]]; pressed, took = (sum(bool(o[k]) for o in all_) for k in ("pressed", "keys")); unknown = sum(state(r) == UNKNOWN for r in runs)
    return f"The list was opened {len(all_)} times, {pressed} of them with a key of the person's pressed meanwhile, and {took} took one" + ". So this says nothing of keys pressed during an opening" * (not pressed) + f". Whether {unknown} of the {len(runs)} runs were clean isn't known: a key went where the app's record doesn't reach" * bool(unknown)

def round_(persons, planted):
    from routes import TOOLS
    from run import RAW, once
    RAW.parent.mkdir(parents=True, exist_ok=True); runs = []
    for job in JOBS:
        tool = TOOLS["thirdhand-new"]()
        for person in range(1, persons + 1):
            r = once(Planted(tool) if planted and not runs else tool, job, person); runs.append(r)
            with RAW.open("a", encoding="utf-8") as f: f.write(json.dumps(r, ensure_ascii=False) + "\n")
            print(f"{'right' if r['right'] else 'wrong'}, {f'NOT CLEAN {found(r)}' if state(r) == DIRTY else state(r)}: {job}, person {person}, {r['ms']} ms, {r['person']['typed'].get(job, 0)} keys meanwhile, {len(r['person']['never_arrived'])} never arrived", flush=True)
        tool.close()
    return runs

class Planted:
    """The new thirdhand, with a fault that isn't its own: once its text is in Email, the app is given the front until a key of the person's has changed that."""
    def __init__(self, tool): self.tool = tool
    def __getattr__(self, name): return getattr(self.tool, name)
    def do(self, job, app):
        from here import front_app
        from jobs import PEOPLE, asked
        email = ("type", "Email", PEOPLE[0]["email"]); text = self.tool.act(app, email); theirs = front_app(); bring(app.id); end = time.time() + 10
        while not any(r["what"] == "changed" and not asked(job, r) for r in app.rows()):
            if time.time() > end: sys.exit(f"nothing was planted. In front before: {theirs}, now: {front_app()}, and the app {app.id} was told {app.rows()[-8:]}")
            time.sleep(.005)
        bring(theirs.rsplit(" ", 1)[-1])
        return text + self.tool.act(app, email) + self.tool.do(job, app)

def bring(pid):
    """Gives an app the front through Accessibility. When the app asked macOS for it itself, no key got into it (run 52206849181)."""
    import ctypes
    ax = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices"); cf = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"); ref = ctypes.c_void_p
    ax.AXUIElementCreateApplication.restype, ax.AXUIElementCreateApplication.argtypes = ref, [ctypes.c_int]; ax.AXUIElementSetAttributeValue.argtypes = [ref] * 3
    cf.CFStringCreateWithCString.restype, cf.CFStringCreateWithCString.argtypes = ref, [ref, ctypes.c_char_p, ctypes.c_uint32]
    code = ax.AXUIElementSetAttributeValue(ax.AXUIElementCreateApplication(int(pid)), cf.CFStringCreateWithCString(None, b"AXFrontmost", 0x08000100), ref.in_dll(cf, "kCFBooleanTrue"))
    if code: sys.exit(f"process {pid} wasn't given the front: Accessibility answers {code}")

def check():
    """Each fault alone has to be found, for what it is, and nothing in a round that is as it should be."""
    form = {"name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}
    def row(at, what, control="", value=None): return {"at": at * 1000, "what": what, "control": control, "value": value}
    def run(job, person, right=True, rows=(), lost=(), typed=8, keys=70, answer="", gone=()):
        """`lost` were taken by an open list, as far as the witness can tell, and `gone` were lost elsewhere."""
        return {"job": job, "run": person, "right": right, "answer": answer, "record": [row(1, "ready"), *rows, *[row(900, "saved", "Save", form)] * right],
                "person": {"began": 0, "typed": {job: typed}, "did": {"keys": keys}, "lost": [{"at_ms": at, "what": f"“{what}” never arrived"} for at, what in gone], "openings": [{"keys": len(lost), "pressed": len(lost)}], "never_arrived": [{"at_ms": at, "what": what} for at, what in (*lost, *gone)]}}
    known = "FAILED: choose \"Plan\". " + EXEMPT["form, page"] + " over the person's work"
    def round_of(native={}, page={}): return [*(run("form, native", p, **(native if p == 1 else {})) for p in (1, 2, 3)), *(run("form, page", p, **{"right": False, "answer": known, **(page if p == 1 else {})}) for p in (1, 2, 3))]
    letter = dict(rows=[row(500, "changed", "Email", form["email"] + "q"), row(700, "changed", "Email", "ada@example.com")], lost=[(499, "key q")])
    cases = {"as it should be": (round_of(), None), "a letter that was put right": (round_of(letter), "NOT CLEAN"), "a Tab that changed nothing": (round_of(dict(rows=[row(500, "key", "", "\t")], lost=[(499, "key Tab")])), "NOT CLEAN"),
             "a letter in the form that is exempt": (round_of(page=letter), "NOT CLEAN"), "a key that a list took": (round_of(dict(lost=[(499, "key q")])), None), "a key that got nowhere": (round_of(dict(gone=[(499, "key q")])), "missing: key q"),
             "a letter after a long drag": (round_of(dict(rows=[row(480, "mouse", "", {"kind": "1"}), *(row(481 + i, "mouse", "", {"kind": "6"}) for i in range(10)), row(560, "mouse", "", {"kind": "2"}), *letter["rows"]], gone=[(480, "down 1,1"), (560, "up 1,1"), *letter["lost"]])), "ada@example.com" + "q"),
             "a wrong native form": (round_of(dict(right=False, answer="FAILED")), "WRONG"), "the page form right": (round_of(page=dict(right=True)), "Remove the exemption"), "the page form wrong in another way": (round_of(page=dict(answer="the server ended")), "not for the reason"),
             "a run missing": (round_of()[:-1], "asked for persons 1 to 3"), "a job missing": (round_of()[:3], "asked for persons 1 to 3"), "none at all": ([], "asked for persons 1 to 3"), "one run twice": (round_of()[:5] + [run("form, page", 1, False, answer=known)], "asked for persons 1 to 3"),
             "a person who hardly typed": (round_of(dict(keys=5)), "only 5 keys"), "nobody typed meanwhile": ([{**r, "person": {**r["person"], "typed": {}}} for r in round_of()], "0 keys were pressed while")}
    wrong = 0
    for name, (runs, want) in cases.items():
        got = verdict(runs, 3); ok = not got if want is None else bool(got) and all(want in g for g in got if "shows nothing" not in g or "shows" in want) and any(want in g for g in got); wrong += not ok; print("ok  " if ok else "FAIL", name, "" if ok else got)
    for name, runs, want in (("a quiet round says so", round_of(), "0 of them with a key of the person's pressed meanwhile, and 0 took one. So this says nothing"), ("a key pressed in an opening is told", round_of(letter), "1 of them with a key of the person's pressed meanwhile, and 1 took one")):
        ok = want in openings(runs) and ("says nothing" in openings(runs)) == ("says nothing" in want); wrong += not ok; print("ok  " if ok else "FAIL", name, "" if ok else openings(runs))
    for name, job, rows, lost, gone, want in rule(row): got = state({**run(job, 1, False, rows, lost, gone=gone)}); ok = got == want; wrong += not ok; print("ok  " if ok else "FAIL", name, "" if ok else got)
    for name, ok in outcomes(row, form): wrong += not ok; print("ok  " if ok else "FAIL", name)
    return wrong

def outcomes(row, form):
    """How a job came out, whose doing it was, and what is quoted of the tool: (what has to be so, whether it is)."""
    from jobs import came_out, whose
    from table import cause
    def run(job, rows, never=(), answer="", tool="Cua Driver", clock=True, listed=0):
        return {"job": job, "tool": tool, "answer": answer, "record": rows, "person": {**({"began": 0, "never_arrived": [{"at_ms": at, "what": what} for at, what in never]} if clock else {}), "lost": [], "openings": [{"keys": listed}]}}
    menu, save, plan, off = [lambda at: row(at, "menu", "Actions > Refresh"), lambda at, **other: row(at, "saved", "Save", {**form, **other}), lambda at: row(at, "changed", "Plan", "Team"), row(290, "changed", "Newsletter", False)]
    right = lambda *a, **k: came_out(run(*a, **k)) is not None; theirs = lambda *a, **k: bool(whose(run(*a, **k)))
    ok3, failed = "run_steps: 3/3 steps ok\n1. click ok: Sent, effect not verified", "run_steps: step 1 of 3 failed\n1. click ERROR (action): input interrupted\n"
    other = {"name": "Grace Hopper", "email": "grace@example.com", "plan": "Enterprise", "newsletter": False}, {"name": "Alan Turing", "email": "alan@example.com", "plan": "Free", "newsletter": True}
    three = [save(300), *(row(at, "saved", "Save", v) for at, v in zip((400, 500), other))]
    return [("the right form saved again is as right as saved once", right("form, page", [save(300)]) and right("form, page", [save(300), save(310), save(900)])), ("saved right and then wrong is wrong", not right("form, page", [save(300), save(900, newsletter=False)])),
            ("saved wrong and then right is right", right("form, page", [save(300, plan="Free"), save(900)])), ("three forms in their order", right("three forms", [three[0], *three]) and not right("three forms", three[:2]) and not right("three forms", three[::-1])),
            ("nothing done is wrong", not right("menu bar", []) and not right("form, page", [])), ("an item their R chose is nobody's knowledge", theirs("menu bar", [menu(200)], [(198, "key r")])), ("also when the tool chose it again later", theirs("menu bar", [menu(200), menu(900)], [(198, "key r")])),
            ("a U chooses no Refresh", not theirs("menu bar", [menu(200)], [(196, "key u")])), ("an R long before, or after, didn't either", not theirs("menu bar", [menu(200)], [(100, "key r"), (201, "key r")])), ("the tool's own save, and their Space after it", not theirs("form, page", [save(300), save(310)], [(308, "key  ")])),
            ("a T of the tool's after their Space made the choice", not theirs("form, Electron", [row(197, "key", "", "t"), plan(199), save(300)], [(160, "key  ")])), ("a T of the tool's after their click too", not theirs("form, page", [row(141, "mouse", "", {"kind": "mousedown"}), row(145, "mouse", "", {"kind": "mouseup"}), row(187, "key", "", "t"), plan(190), save(300)], [(60, "down 5,5"), (144, "up 5,5")])),
            ("the tool's click after theirs", not theirs("form, page", [plan(100), row(199, "mouse", "", {"kind": "mouseup"}), row(214, "mouse", "", {"kind": "mousedown"}), row(215, "mouse", "", {"kind": "mouseup"}), row(216, "changed", "Newsletter", True), save(400)], [(120, "down 5,5"), (199, "up 5,5")])),
            ("their Control after their Space says nothing of who made the choice", all(theirs("form, page", [row(199, "key", "", control), plan(200), save(300)], [(170, "key  ")]) for control in ("Control", "ControlKey", "LeftCtrl", 17))),
            ("their own Space is no tool's key", theirs("form, page", [row(196, "key", "", "t"), row(199, "key", "", " "), plan(200), save(300)], [(198, "key  ")])), ("their next Space, after the tool's T, and not logged", theirs("form, page", [row(180, "key", "", "t"), plan(200), save(300)], [(160, "key  "), (195, "key  ")])), ("their own key as each app logs it", all(theirs("form, native", [row(199, "key", "", space), plan(200), save(300)], [(198, "key  ")]) for space in (" ", "Space", 32))), ("a form their Space saved", theirs("form, page", [save(300)], [(298, "key  ")])), ("a choice their click may have made", theirs("form, page", [plan(200), save(300)], [(190, "up 5,5")])), ("a list took a key without a name", theirs("form, native", [plan(200), save(300)], clock=False, listed=1) and not theirs("form, native", [plan(200), save(300)], clock=False)),
            ("an error it got past isn't quoted", "no error" in (said := cause(run("form, page", [save(300, plan="Free")], answer=failed + ok3))) and "interrupted" not in said and 'plan "Free"' in said), ("the last error is", "input interrupted" in cause(run("form, page", [], answer=ok3 + failed))),
            ("what their Space undid is said", "2 ms after their Space" in cause(run("form, page", [off, save(300, newsletter=False)], [(288, "key  ")], ok3)))]

def rule(row):
    """What `state` has to say. We called runs clean three times that weren't, and each of those has its record here: (its name, the job, the app's rows, what a list took, what was lost elsewhere, the answer)."""
    a, b = ({"name": n, "email": e, "plan": p, "newsletter": t} for n, e, p, t in (("Ada Lovelace", "ada@example.com", "Team", True), ("Grace Hopper", "grace@example.com", "Enterprise", False)))
    saved, click = row(300, "saved", "Save", a), [row(100, "mouse", "", {"kind": "mousedown"}), row(102, "mouse", "", {"kind": "mouseup"})]; name, email = [row(at, "changed", "Email", v) for at, v in ((200, "ada@example.com"), (210, "ada@example.com" + "q"))], (199, "key q")
    return [("mistake 1: a letter in the form, put right before Save", "form, page", [*name, row(220, "changed", "Email", "ada@example.com"), saved], [email], [], DIRTY),
            ("mistake 2: a click of theirs in the app", "form, page", [row(100, "mouse", "", {"kind": "mousedown"}), row(190, "mouse", "", {"kind": "mouseup"}), saved], [], [(98, "down 5,5"), (187, "up 5,5")], DIRTY),
            ("a click of theirs that is in no record", "radio of its own", [], [], [(98, "down 5,5"), (187, "up 5,5")], DIRTY), ("mistake 3: a key that only the open list can have had", "form, native", [saved], [(150, "copy left 1")], [], UNKNOWN),
            ("a key that opened the list's other choice in the first of three forms", "three forms", [row(150, "changed", "Plan", "Enterprise"), row(160, "changed", "Plan", "Team"), saved], [(149, "key e")], [], DIRTY),
            ("the same choice in the second form, where it is asked for", "three forms", [row(150, "changed", "Plan", "Team"), saved, row(400, "changed", "Plan", "Enterprise"), row(500, "saved", "Save", b)], [(399, "key x")], [], UNKNOWN),
            ("a field emptied after it had its text", "form, page", [name[0], row(210, "changed", "Email", ""), row(220, "changed", "Email", "ada@example.com"), saved], [(209, "key x")], [], DIRTY),
            ("a field that a tool empties and then writes letter by letter", "form, page", [row(at, "changed", "Email", v) for at, v in ((90, ""), (95, "a"), (99, "ada@example.com"))] + [saved], [(150, "key x")], [], UNKNOWN),
            ("the tool's F10, which win32 logs as 121, while a list took their y", "menu bar", [row(200, "key", "", 121)], [(199, "key y")], [], UNKNOWN),
            ("the tool's own click, while a list took a key", "form, page", [*click, saved], [(99, "key x")], [], UNKNOWN), ("nothing lost, whatever the tool does", "form, page", [*click, name[1], saved], [], [], CLEAN)]

if __name__ == "__main__":
    if sys.argv[1] == "check": sys.exit(bool(check()))
    persons = int(sys.argv[1]); runs = round_(persons, "--planted" in sys.argv); bad = verdict(runs, persons)
    print(*(f"FAILED {b}" for b in bad), sep="\n"); print(f"{'red' if bad else 'green'}: {len(JOBS)} forms, {persons} persons each. {openings(runs)}"); sys.exit(bool(bad))
