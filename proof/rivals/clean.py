"""The round that guards the new thirdhand: it fills in forms behind somebody who types, and nothing of theirs may ever have been in the app.

  clean.py PERSONS             persons 1 to PERSONS, on a hosted Mac
  clean.py PERSONS --planted   the same, but in the first form the app is given the front until a key of the person's is in Email, and that is put right again.
                               It must come out red for that: a round that can't fail shows nothing
  clean.py check               only the verdict, tried with made-up runs. Anywhere

Red too: a form that comes out wrong, and a round that shows nothing, because a run is missing or the person hardly typed. A program that doesn't start ends it.
"""
import json, sys, time
from jobs import clean, dirt, theirs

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
            if not clean(r): bad.append(f"{who}: IN THE APP: {found(r)}")
            if r["right"] and known: bad.append(f"{who}: it came out right. Remove the exemption: EXEMPT in proof/rivals/clean.py")
            if not r["right"] and not (known and known in r["answer"]): bad.append(f"{who}: WRONG{', and not for the reason it is exempt for' * bool(known)}: {r['answer'][-600:]!r}")
    return bad

def found(r):
    """What was in the app: each key and each change once, by name, and how many rows of the mouse. A drag has many, and hid the letter in run 52209521149."""
    rows = [(x["what"], x["control"], x["value"]) for x in sorted(dirt(r) + theirs(r["record"], r["person"]), key=lambda x: x["at"])]; mouse = sum(what in ("mouse", "scroll") for what, _, _ in rows)
    return [x for i, x in enumerate(rows) if x[0] not in ("mouse", "scroll") and x not in rows[:i]][:8] + [f"{mouse} rows of the mouse"] * bool(mouse)

def openings(runs):
    """How much the round can say of the app's list. A clean one in which nobody pressed a key as the list was open was only quiet."""
    all_ = [o for r in runs for o in r["person"]["openings"]]; pressed, took = (sum(bool(o[k]) for o in all_) for k in ("pressed", "keys"))
    return f"The list was opened {len(all_)} times, {pressed} of them with a key of the person's pressed meanwhile, and {took} took one" + ". So this says nothing of keys pressed during an opening" * (not pressed)

def round_(persons, planted):
    from routes import TOOLS
    from run import RAW, once
    RAW.parent.mkdir(parents=True, exist_ok=True); runs = []
    for job in JOBS:
        tool = TOOLS["thirdhand-new"]()
        for person in range(1, persons + 1):
            r = once(Planted(tool) if planted and not runs else tool, job, person); runs.append(r)
            with RAW.open("a", encoding="utf-8") as f: f.write(json.dumps(r, ensure_ascii=False) + "\n")
            print(f"{'right' if r['right'] else 'wrong'}, {'clean' if clean(r) else f'NOT CLEAN {found(r)}'}: {job}, person {person}, {r['ms']} ms, {r['person']['typed'].get(job, 0)} keys meanwhile, {len(r['person']['never_arrived'])} never arrived", flush=True)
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
    def run(job, person, right=True, rows=(), lost=(), typed=8, keys=70, answer=""):
        return {"job": job, "run": person, "right": right, "answer": answer, "record": [row(1, "ready"), *rows, *[row(900, "saved", "Save", form)] * right],
                "person": {"began": 0, "typed": {job: typed}, "did": {"keys": keys}, "lost": [], "openings": [{"keys": len(lost), "pressed": len(lost)}], "never_arrived": [{"at_ms": at, "what": what} for at, what in lost]}}
    known = "FAILED: choose \"Plan\". " + EXEMPT["form, page"] + " over the person's work"
    def round_of(native={}, page={}): return [*(run("form, native", p, **(native if p == 1 else {})) for p in (1, 2, 3)), *(run("form, page", p, **{"right": False, "answer": known, **(page if p == 1 else {})}) for p in (1, 2, 3))]
    letter = dict(rows=[row(500, "changed", "Email", form["email"] + "q"), row(700, "changed", "Email", "ada@example.com")], lost=[(499, "key q")])
    cases = {"as it should be": (round_of(), None), "a letter that was put right": (round_of(letter), "IN THE APP"), "a Tab that changed nothing": (round_of(dict(rows=[row(500, "key", "", "\t")], lost=[(499, "key Tab")])), "IN THE APP"),
             "a letter in the form that is exempt": (round_of(page=letter), "IN THE APP"), "a key that was lost and got nowhere": (round_of(dict(lost=[(499, "key q")])), None),
             "a letter after a long drag": (round_of(dict(rows=[*(row(480 + i, "mouse", "", {"x": i}) for i in range(12)), *letter["rows"]], lost=[(480, "down 1,1"), (491, "up 1,1"), *letter["lost"]])), "ada@example.com" + "q"),
             "a wrong native form": (round_of(dict(right=False, answer="FAILED")), "WRONG"), "the page form right": (round_of(page=dict(right=True)), "Remove the exemption"), "the page form wrong in another way": (round_of(page=dict(answer="the server ended")), "not for the reason"),
             "a run missing": (round_of()[:-1], "asked for persons 1 to 3"), "a job missing": (round_of()[:3], "asked for persons 1 to 3"), "none at all": ([], "asked for persons 1 to 3"), "one run twice": (round_of()[:5] + [run("form, page", 1, False, answer=known)], "asked for persons 1 to 3"),
             "a person who hardly typed": (round_of(dict(keys=5)), "only 5 keys"), "nobody typed meanwhile": ([{**r, "person": {**r["person"], "typed": {}}} for r in round_of()], "0 keys were pressed while")}
    wrong = 0
    for name, (runs, want) in cases.items():
        got = verdict(runs, 3); ok = not got if want is None else bool(got) and all(want in g for g in got if "shows nothing" not in g or "shows" in want) and any(want in g for g in got); wrong += not ok; print("ok  " if ok else "FAIL", name, "" if ok else got)
    for name, runs, want in (("a quiet round says so", round_of(), "0 of them with a key of the person's pressed meanwhile, and 0 took one. So this says nothing"), ("a key pressed in an opening is told", round_of(letter), "1 of them with a key of the person's pressed meanwhile, and 1 took one")):
        ok = want in openings(runs) and ("says nothing" in openings(runs)) == ("says nothing" in want); wrong += not ok; print("ok  " if ok else "FAIL", name, "" if ok else openings(runs))
    return wrong

if __name__ == "__main__":
    if sys.argv[1] == "check": sys.exit(bool(check()))
    persons = int(sys.argv[1]); runs = round_(persons, "--planted" in sys.argv); bad = verdict(runs, persons)
    print(*(f"FAILED {b}" for b in bad), sep="\n"); print(f"{'red' if bad else 'green'}: {len(JOBS)} forms, {persons} persons each. {openings(runs)}"); sys.exit(bool(bad))
