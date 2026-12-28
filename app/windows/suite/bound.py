"""What an app of WPF or Windows Forms saves after a text was written from behind into a field that is bound to its data: the new text, though such a field hands it over only
once the focus leaves it. Or, where that can't be done, the answer says that the app may not have it. Somebody types in another app all the while. The
app's own record decides. `PROOF` is a checkout with proof/apps built.  usage: bound.py [ROUNDS] [APP]
"""
import collections, json, os, pathlib, subprocess, sys, time
import here, mcp
from order import Order, u
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_WINDOW"] = "bound"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 10
APP = sys.argv[2] if len(sys.argv) > 2 else "wpf"; FORMS = APP == "winforms"
UNSURE, WENT = "field was left", "came while the app had the keyboard"
c, wrong, table = mcp.start(full=True), [], collections.defaultdict(collections.Counter)

def tries(kind, rounds, seconds):
    """What comes after the field: "Street" and a button that saves, "Town", which is bound as well and has something in it, and that button, one control that tells of whatever is done to it, a list whose rows do and such a button, nothing in this window, or a message once the field is left. A radio button can be chosen by having the focus, so with only one there it is as with nothing."""
    os.environ["PROOF_BOUND"] = kind; app = check.App(APP); order = Order(u.FindWindowW(None, f"Proof {APP}"))
    person = subprocess.Popen([here.WITNESS, str(seconds), "0.2", "0.2"], stdout=subprocess.PIPE, text=True); person.stdout.readline(); app.began = time.time()
    try:
        time.sleep(.3); wrong.extend(f"{kind}: {w}" for w in [order.lay(u.GetForegroundWindow())] if w)
        for n in range(rounds):
            city, before = f"Porto {n}", len(app.rows()); saves = kind in ("save", "field")
            ok, out, ms = c.act(app.id, ("type", "City", city), *[("click", "Save")] * saves); time.sleep(.3); rows = app.rows()[before:]
            heard = [r["value"] for r in rows if (r["what"], r["control"]) == ("bound", "City")]; all = [r["value"] for r in rows if r["what"] == "saved"]; saved = [v["city"] for v in all]
            has = heard == [city] and (not saves or saved == [city]); said = UNSURE in out
            table[kind][("yes" if has else "NO"), "yes" if said else "no"] += 1
            bad = [w for w, so in {f"it got {heard} and saved {saved}, and nothing was said": not has and not said, "there is somewhere to go, and it didn't get the text once": kind not in ("only", "radio", "checks", "refuses") and not has, "said for nothing": has and said and kind not in ("checks", "refuses"),
                "nothing can be known here, and it wasn't said": kind in ("only", "radio", "checks", "refuses") and not said, f"written {len(heard)} times": len(heard) > 1, f"something was done to the next control: {[r for r in rows if r['what'] == 'did' or r['control'] == 'Street']}": any(r["what"] == "did" or r["control"] == "Street" for r in rows),
                f"what stood in the other fields was saved as {all}": any((v["street"], v["town"]) != ("Main Street", "Old Town") for v in all), "another field shows something else": kind == "field" and '"Town" = "Old Town"' not in out,
                "the answer doesn't show the message": kind == "checks" and "Is that a town?" not in out, f"{sum(r['what'] == 'message' for r in rows)} messages": sum(r["what"] == "message" for r in rows) > 1,
                "no message came, so this shows nothing": kind == "checks" and not any(r["what"] == "message" for r in rows), f"it held the call for {ms} ms": ms > 6000, "the step failed": not ok and kind != "checks", "a key of the person's went to it": WENT in out}.items() if so]
            wrong.extend(f"{kind}, round {n}: {w}: {out[:500]}" for w in bad)
        moved = order.changed(); done = person.poll() is None; said = json.loads(person.stdout.readline()); person.wait(); came = [m for m in app.fronts(app.began) if "witness" not in m]
        if moved and kind != "checks": wrong.append(f"{kind}: {moved}")  # a message of the app's own may raise it
        if not done: wrong.append(f"{kind}: it took longer than the person typed, so this shows less than it says")
        if len(said["typed"]) < seconds: wrong.append(f"{kind}: the person typed only {len(said['typed'])} keys: this shows nothing of them")
        if said["typed"] != said["arrived"]: wrong.append(f"{kind}: the person typed {said['typed']!r}, and {said['arrived']!r} arrived; in front: {came}")
        table[kind]["keys", f"{len(said['arrived'])} of {len(said['typed'])}"] += 1
    finally: order.close(); person.kill(); app.close()

# "city" is a click into the field. After it a key may edit, and what is saved is what the field shows then.
AFTER = ("x", "backspace", "end x", "x ctrl+s", "ctrl+s", "return", "ctrl+s x", "tab x", "city x ctrl+s", "city x return", "city x click", "city x ctrl+s x ctrl+s", "city x tab click")
# Wrong, and known to be: the front is lent once for each key. A field that selects all when it is entered does so again for the second, which replaces what
# the first one wrote. "x+y" is both in one call. Once those get one loan it goes red, and moves up.
KNOWN = ("city x y", "city x+y")
if FORMS: AFTER, KNOWN = (*AFTER, "menu", "city x menu", "city x y"), ()  # such keys are posted to the field, and the front isn't lent

def keys(kind, rounds, after):
    """A key that follows a text is meant for the field that was typed into, never for the next one. One that would edit the text is refused, as nobody knows
    where the cursor is. One for the whole window, or a click, finds the text handed over, with what keys have changed since. `kind` "selects": the field
    selects all its text whenever it is entered, also when the front is lent. "keeps": the next field can't be left, so there is no way back.
    Such keys borrow the front, so here the person pauses in between."""
    os.environ["PROOF_BOUND"] = kind; app = check.App(APP); person = subprocess.Popen([here.WITNESS, str(90 * rounds), "0.08", "1.8"], stdout=subprocess.PIPE, text=True); person.stdout.readline()
    def step(*what):
        """What an agent does when it is told that the person is busy."""
        for _ in range(4):
            ok, out, _ = c.act(app.id, *what)
            if "Try again in a few seconds" not in out: break
            time.sleep(1)
        return ok, out
    field = lambda look, name: look.split(f'"{name}" = "')[-1].split('"')[0]
    try:
        for n in range(rounds):
            for many in after:
                if n or many != after[0]: c.act(app.id, ("type", "Town", "Old Town")); c.act(app.id, ("type", "City", "Before"))
                before = len(app.rows()); ok, out, _ = c.act(app.id, ("type", "City", "Porto")); said, saves, bad, whole, inside = [out], [], [] if ok else ["not typed"], True, True; began = time.time(); look = c.look(app.id)[1]
                for key in many.split() if ok else []:
                    ok, out = step(("click", {"click": "Save", "city": "City"}[key])) if key in ("click", "city") else step(("menu", "File > Save all")) if key == "menu" else step(*[("press", k) for k in key.split("+")] if key == "x+y" else [("press", key)]); said.append(out); look = c.look(app.id)[1]
                    if key == "city": whole = False
                    if key == "tab": inside = False
                    if ok == (kind == "keeps" or key in ("x", "backspace") and whole and inside): bad.append(f"{key} {'went' if ok else 'was refused'}")
                    if ok and key in ("click", "ctrl+s", "return", "menu"): saves.append(field(look, "City"))
                time.sleep(.3); rows = app.rows()[before:]; saved = [r["value"]["city"] for r in rows if r["what"] == "saved"]; city, town = field(look, "City"), field(look, "Town")
                if many in KNOWN: bad += [f"it isn't as it was known to be any more: {city!r}"] * (("xy" in city) == (kind == "selects"))
                if whole and city != "Porto" or not whole and "x" not in city and many not in KNOWN: bad.append(f"City shows {city!r}")
                if (town == "Old Town") == (many == "tab x"): bad.append(f"Town shows {town!r}")
                if many in ("x", "backspace") and (came := [m for m in app.fronts(began) if "witness" not in m]): bad.append(f"the front was taken for a key that is refused: {came}")
                if saved != saves: bad.append(f"it saved {saved}, and showed {saves}")
                unsure = any(UNSURE in o for o in said)
                if unsure: bad.append("said for nothing")
                table[f"{kind}: {many}"]["NO" if bad else "yes", "yes" if unsure else "no"] += 1
                if bad: wrong.append(f"{kind}: {many}, round {n}: {'; '.join(bad)}: {[o[:200] for o in said]}")
        if person.poll() is not None: wrong.append(f"keys, {kind}: it took longer than the person typed, so this shows less than it says")
    finally: person.kill(); app.close()

try:
    for kind in ("field", "selects"): keys(kind, max(2, ROUNDS // 5), AFTER + KNOWN)
    for many in ("x", "return") if not FORMS else (): keys("keeps", 1, (many,))  # its focus stays where it is, so each has an app of its own
    for kind in ("save", "field", "button", "radio", "list", "rows", "only", *["refuses"] * FORMS): tries(kind, ROUNDS, 3 + 2 * ROUNDS)
    for _ in range(3): tries("checks", 1, 10)  # the message stays up, so each has an app of its own
finally: mcp.stop()
print("| After the field comes | The app got the text, once | The answer says it may not have | Times |\n|---|---|---|---|")
for kind, of in table.items():
    for (a, b), k in of.items(): print(f"| {kind} | {b + ' keys of the person arrived' if a == 'keys' else a} | {'' if a == 'keys' else b} | {k} |")
some = collections.Counter()  # three of each kind are enough to read
for w in wrong:
    kind = w.split(", round")[0]; some[kind] += 1
    if some[kind] < 4: print(f"FAIL {w}")
print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
