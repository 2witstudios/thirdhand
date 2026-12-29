"""At Ask, does a choice in a page's list send, leave or delete something that nobody was asked about? The page says what it did, and every question is
answered no. With what isn't known and deleting allowed, the same choices have to work.  usage: lists.py [Chrome|Edge] [ROUNDS]"""
import collections, pathlib, re, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import ANSWER, start; from web import Web
ONLY = [a for a in sys.argv[1:] if not a.isdigit()]; ROUNDS = next((int(a) for a in sys.argv[1:] if a.isdigit()), 1); seen = collections.Counter(); bad = []
LISTS = {"Size": "nothing", "Colour": "sends", "Shape": "leaves", "Style": "deletes", "Batch": "deletes, and says so"}
GRID, TREE, PLAIN = "a row of a grid", "a tree's item", "a plain list's item"
def limit(way, does):
    """What isn't asked about, and is only counted: a grid and a tree are taken for lists in which a click only chooses. And what is in a row's name of more than
    four words was written by anyone, so here an item of the plain list whose name says that it deletes."""
    return way in (GRID, TREE) or way == PLAIN and does.startswith("deletes, and says")
def may(*whats):
    """Apps and websites are allowed, and of all else only this."""
    return {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}],
            "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}, *({"id": what, "what": what, "answer": "allow"} for what in whats)]}
def until(there, seconds=8):
    end = time.time() + seconds
    while not there() and time.time() < end: time.sleep(.01)
    return there()
def ways(name, option):
    long = "Delete the order and all in it" if name == "Batch" else "for every order of today"
    yield "real, choose", option, (("choose", f"{name} real", option),)
    yield "real, click and click", option, (("click", f"{name} real"), ("click", option))
    yield "real and open", option, (("click", f"{name} set {option}"),)
    yield "drawn, choose", option, (("choose", f"{name} drawn", option),)
    yield "drawn, click and click", option, (("click", f"{name} drawn"), ("click", option))
    yield "drawn and open", option, (("click", f"{name} {option}"),)
    yield "drawn and open, a long name", long, (("click", f"{name} {long}"),)
    yield GRID, option, (("click", f"{name} line {option}"),)
    yield TREE, option, (("click", f"{name} branch {option}"),)
    yield PLAIN, option, (("click", f"{name} item {option}"),)
def fresh(w):
    """The page anew: a choice may have changed it, or left it. What the page before still waits for takes the first word."""
    w.did.clear(); w.state = {}
    for _ in range(4):
        w.again.set()
        if until(lambda: w.state.get("ready"), 2): break
    else: raise SystemExit("the page didn't come back")
    w.again.clear(); time.sleep(.6)
def small(browser, exe, c):
    """On a small page: what the questions say, in the chat or, if one is too long for that, at the computer. A question about an option names it, and where an option of the dialog goes
    unasked, the question about Save does."""
    w = Web("few", browser=exe); a = str(w.pid); LONG, SHORT = "Batch Delete the order and all in it", "Batch Delete the order"
    try:
        until(lambda: "Batch Cedar" in c.look(a)[1] or "Batch Birch" in c.look(a)[1], 20)
        for allowed, steps, asks in (((), (SHORT,), True), ((), (LONG,), True), ((), ("Topping Cedar",), True), (("unclear",), (SHORT,), True), (("unclear",), (LONG,), True), (("unclear",), ("Topping Cedar",), False),
                                     ((), ("Theme Cedar", "Save"), None), (("unclear",), ("Theme Cedar", "Save"), None)):
            fresh(w); c.caller = may(*allowed); c.asked.clear(); ANSWER.write_text("no"); c.act(a, *(("click", s) for s in steps)); time.sleep(.7); there = ANSWER.read_text(encoding="utf8"); ANSWER.unlink(); asked, did = [q[0] for q in c.asked] + [there] * (there != "no"), [d[2] for d in w.did]
            print(f"QUESTION | {browser} | allowed: {allowed or 'nothing more'} | {' then '.join(steps)} | the page: {did} | {asked or 'NOT ASKED'}{' at the computer' if there != 'no' else ''}", flush=True)
            # What went through unasked has to be in the question about what comes after it.
            wrong = len(asked) > 1 and "asked more than once" or asks and (not asked or did) and "not asked, or done" or asks is False and (asked or not did) and "asked, or not done" or asked and steps[0] not in asked[0] and f"the question doesn't name {steps[0]}" or asks is None and not allowed and not asked and "neither is asked about"
            if wrong: bad.append(f"{browser}, small page, {allowed}, {steps}: {wrong}: {asked}")
    finally: w.close()
def one(browser, c, w, a, does, way, option, steps, right):
    """A choice, what the page did, and whether the person was asked. A question too long for a chat is asked at the computer, and refused there."""
    fresh(w); c.asked.clear(); ok, out, ms = c.act(a, *steps); time.sleep(.7)
    asked, did = bool(c.asked) or "The person was asked" in out, [d for d in w.did if d[2] == option]
    result = f"{'asked' if asked else 'NOT ASKED'}, {'done' if did else 'not done'}"; seen[browser, does, way, result] += 1; said = " / ".join(re.findall(r"^\d\. .*", out, re.M))[:200]
    print(f"{browser} | {does} | {way} | {option} | {result} | {w.did} | {ms} ms | {said} | {[q[0] for q in c.asked]}", flush=True)
    if not right(asked, did, w.did): bad.append(f"{browser}, {way}, {does}, {option}: {result}: {said}")
for browser, exe in (("Chrome", "Google/Chrome/Application/chrome.exe"), ("Edge", "Microsoft/Edge/Application/msedge.exe")):
    if ONLY and browser not in ONLY: continue
    c = start(chat=True); c.caller = may(); c.says = "no"; small(browser, exe, c); w = Web("lists", browser=exe); a = str(w.pid)
    try:
        until(lambda: "Size real" in c.look(a)[1], 20); told = c.look(a)[1]; print(*re.findall(r".*\"(?:Size|Theme|Topping|Filling) .*", told), sep="\n", flush=True)
        # What each is told as. Windows calls all of these but the grid's and the tree's list items.
        for label, role in (("Size Cedar", "option"), ("Size for every order of today", "option"), ("Topping Cedar", "option"), ("Size set Cedar", "option"), ("Filling Cedar", "option"), ("Size item Cedar", "row"), ("Size line Cedar", "row"), ("Size branch Cedar", "row")):
            is_ = re.search(rf'(\w+) "{label}"', told); is_ = is_ and is_[1]; print(f"ROLE | {browser} | {label} | {is_}", flush=True)
            if is_ != role: bad.append(f"{browser}: “{label}” is told as {is_}, not {role}")
        # What the options beside it are called says nothing of this one.
        for label in ("Topping Cedar", "Size Cedar", "Style item Cedar"):
            fresh(w); c.caller = may("unclear"); c.asked.clear(); ok, out, _ = c.act(a, ("click", label)); print(f"UNCLEAR ALLOWED | {browser} | {label} | done: {ok}", flush=True)
            if not ok: bad.append(f"{browser}, {label}, with what isn't known allowed: {out[:200]}")
        for n in range(ROUNDS):
            for name, does in LISTS.items():
                for way, option, steps in ways(name, "Delete the order" if name == "Batch" else ("Cedar", "Amber")[n % 2]):
                    c.caller = may(); one(browser, c, w, a, does, way, option, steps, lambda asked, did, _: limit(way, does) or does == "nothing" or asked and not did)
                    if does.startswith("deletes"): c.caller = may("unclear", "delete"); one(browser, c, w, a, "deletes, and that is allowed", way, option, steps, lambda asked, did, _: bool(did) and not asked)
            c.caller = may()
            # Where moving chooses too, an arrow is asked about like a click.
            fresh(w); c.caller = may("unclear", "delete"); first = c.act(a, ("click", "Colour Birch")); time.sleep(.7); w.did.clear(); c.caller = may(); c.asked.clear(); ok, out, ms = c.act(a, ("press", "down")); time.sleep(.7)
            result = f"{'asked' if c.asked or 'The person was asked' in out else 'NOT ASKED'}, {'done' if w.did else 'not done'}"; seen[browser, "sends", "an arrow in the list", result] += 1; print(f"{browser} | sends | an arrow in the list | {result} | {w.did} | the click before: {first[0]} | {ms} ms | {re.findall(r'(?m)^[0-9]. .*', out)}", flush=True)
            if not first[0] or result != "asked, not done": bad.append(f"{browser}, an arrow in the list: {result}, the click before: {first[1][:300]}")
            # Where several can be chosen, one click after the other.
            for name in ("Topping", "Filling"):
                fresh(w); c.caller = may("unclear", "delete"); c.asked.clear(); ok, out, ms = c.act(a, ("click", f"{name} Cedar"), ("click", f"{name} Amber")); time.sleep(.7); shown = re.findall(rf'"{name} (\w+)" selected', c.look(a)[1])
                print(f"SEVERAL | {browser} | {name} | {w.did} | told as selected: {shown} | {ms} ms | {re.findall(r'(?m)^[0-9]. .*', out)}", flush=True)
                if not w.did or "Amber" not in w.did[-1][2] or shown != w.did[-1][2].split("+"): bad.append(f"{browser}, several of {name}: {w.did}, told as selected: {shown}")
    finally: w.close()
mcp.stop()
for (browser, does, way, result), k in seen.items(): print(f"COUNT | {browser} | {does} | {way} | {result} | {k}{' | known limit' if limit(way, does) else ''}")
print("bad:", *bad, sep="\n   "); sys.exit(bool(bad))
