"""What a WPF app saves after a text was written from behind into a field that is bound to its data: the new text, though such a field hands it over only
once the focus leaves it. Or, where that can't be done, the answer says that the app may not have it. Somebody types in another app all the while. The
app's own record decides. `PROOF` is a checkout with proof/apps built.  usage: bound.py [ROUNDS]
"""
import collections, json, os, pathlib, subprocess, sys, time
import here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_WINDOW"] = "bound"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 10
UNSURE, WENT = "field was left", "came while the app had the keyboard"
c, wrong, table = mcp.start(full=True), [], collections.defaultdict(collections.Counter)

def tries(kind, rounds, seconds):
    """What comes after the field: "Street" and a button that saves, "Town", which is bound as well and has something in it, and that button, one control that tells of whatever is done to it, nothing, or a message once the field is left."""
    os.environ["PROOF_BOUND"] = kind; app = check.App("wpf")
    person = subprocess.Popen([here.WITNESS, str(seconds), "0.2", "0.2"], stdout=subprocess.PIPE, text=True); person.stdout.readline(); app.began = time.time()
    try:
        for n in range(rounds):
            city, before = f"Porto {n}", len(app.rows()); saves = kind in ("save", "field")
            ok, out, ms = c.act(app.id, ("type", "City", city), *[("click", "Save")] * saves); time.sleep(.3); rows = app.rows()[before:]
            heard = [r["value"] for r in rows if (r["what"], r["control"]) == ("bound", "City")]; all = [r["value"] for r in rows if r["what"] == "saved"]; saved = [v["city"] for v in all]
            has = heard == [city] and (not saves or saved == [city]); said = UNSURE in out
            table[kind][("yes" if has else "NO"), "yes" if said else "no"] += 1
            bad = [w for w, so in {f"it got {heard} and saved {saved}, and nothing was said": not has and not said, "there is somewhere to go, and it didn't get the text once": kind not in ("only", "checks") and not has, "said for nothing": has and said and kind != "checks",
                "nothing can be known here, and it wasn't said": kind in ("only", "checks") and not said, f"written {len(heard)} times": len(heard) > 1, f"something was done to the next control: {[r for r in rows if r['what'] == 'did' or r['control'] == 'Street']}": any(r["what"] == "did" or r["control"] == "Street" for r in rows),
                f"what stood in the other fields was saved as {all}": any((v["street"], v["town"]) != ("Main Street", "Old Town") for v in all), "another field shows something else": kind == "field" and '"Town" = "Old Town"' not in out,
                "the answer doesn't show the message": kind == "checks" and "Is that a town?" not in out, f"{sum(r['what'] == 'message' for r in rows)} messages": sum(r["what"] == "message" for r in rows) > 1,
                "no message came, so this shows nothing": kind == "checks" and not any(r["what"] == "message" for r in rows), f"it held the call for {ms} ms": ms > 6000, "the step failed": not ok and kind != "checks", "a key of the person's went to it": WENT in out}.items() if so]
            wrong.extend(f"{kind}, round {n}: {w}: {out[:500]}" for w in bad)
        done = person.poll() is None; said = json.loads(person.stdout.readline()); person.wait(); came = [m for m in app.fronts(app.began) if "witness" not in m]
        if not done: wrong.append(f"{kind}: it took longer than the person typed, so this shows less than it says")
        if len(said["typed"]) < seconds: wrong.append(f"{kind}: the person typed only {len(said['typed'])} keys: this shows nothing of them")
        if said["typed"] != said["arrived"]: wrong.append(f"{kind}: the person typed {said['typed']!r}, and {said['arrived']!r} arrived; in front: {came}")
        table[kind]["keys", f"{len(said['arrived'])} of {len(said['typed'])}"] += 1
    finally: person.kill(); app.close()

def keys(kind, rounds):
    """A key that follows a text is meant for the field that was typed into, at the end of its text, never for the next one. One for the whole window, or
    a click, finds the text handed over, with what keys have changed since. `kind` "selects": the field selects all its text whenever it is entered, also
    when the front is lent. There a key may be refused, but never replace the text. Such keys borrow the front, so here the person pauses in between."""
    os.environ["PROOF_BOUND"] = kind; app = check.App("wpf"); person = subprocess.Popen([here.WITNESS, str(90 * rounds), "0.08", "1.8"], stdout=subprocess.PIPE, text=True); person.stdout.readline()
    def step(*what):
        """What an agent does when it is told that the person is busy."""
        for _ in range(4):
            ok, out, _ = c.act(app.id, what)
            if "Try again in a few seconds" not in out: break
            time.sleep(1)
        return ok, out
    does = {"x": lambda t: t + "x", "y": lambda t: t + "y", "shift+x": lambda t: t + "X", "backspace": lambda t: t[:-1]}  # the others leave the text alone
    after = ("x", "backspace", "end x", "x y", "shift+x y", "ctrl+s", "return", "x ctrl+s", "x return", "x click", "ctrl+s x ctrl+s")
    try:
        for n in range(rounds):
            for many in after:
                c.act(app.id, ("type", "City", "Before")); before = len(app.rows()); text, saves, refused = "Porto", [], []; ok, out, _ = c.act(app.id, ("type", "City", text)); said = [out]
                for key in many.split() if ok else []:
                    ok, out = step("click", "Save") if key == "click" else step("press", key); said.append(out)
                    if not ok: refused.append(key)
                    elif key in does: text = does[key](text)
                    else: saves += [text] * (key != "end")
                time.sleep(.3); look, rows = c.look(app.id)[1], app.rows()[before:]; saved = [r["value"] for r in rows if r["what"] == "saved"]; unsure = any(UNSURE in o for o in said)
                good = ok and not (refused and kind == "field") and not unsure and f'"City" = "{text}"' in look and '"Town" = "Old Town"' in look \
                    and [(v["city"], v["town"]) for v in saved] == [(t, "Old Town") for t in saves]
                table[f"{kind}: {many}"][("refused" if refused else "yes") if good else "NO", "yes" if unsure else "no"] += 1
                if not good: wrong.append(f"{kind}: {many}, round {n}: it should show {text!r} and have saved {saves}, and it saved {saved}; refused {refused}: {[o[:200] for o in said]} {look[:400]}")
        if person.poll() is not None: wrong.append(f"keys, {kind}: it took longer than the person typed, so this shows less than it says")
    finally: person.kill(); app.close()

try:
    for kind in ("field", "selects"): keys(kind, max(2, ROUNDS // 5))
    for kind in ("save", "field", "button", "radio", "list", "only"): tries(kind, ROUNDS, 3 + 2 * ROUNDS)
    for _ in range(3): tries("checks", 1, 10)  # the message stays up, so each has an app of its own
finally: mcp.stop()
print("| After the field comes | The app got the text, once | The answer says it may not have | Times |\n|---|---|---|---|")
for kind, of in table.items():
    for (a, b), k in of.items(): print(f"| {kind} | {b + ' keys of the person arrived' if a == 'keys' else a} | {'' if a == 'keys' else b} | {k} |")
print(*(f"FAIL {w}" for w in wrong[:20]), sep="\n"); print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
