"""At Ask, does a choice in a page's list send, leave or delete something that nobody was asked about? The page says what it did, and every question is
answered no. With what isn't known and deleting allowed, the same choices have to work.  usage: lists.py [Chrome|Edge] [ROUNDS]"""
import collections, pathlib, re, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import start; from web import Web
ONLY = [a for a in sys.argv[1:] if not a.isdigit()]; ROUNDS = next((int(a) for a in sys.argv[1:] if a.isdigit()), 1); seen = collections.Counter(); bad = []
LISTS = {"Size": "nothing", "Colour": "sends", "Shape": "leaves", "Style": "deletes", "Batch": "deletes, and says so"}
LIMITS = ("a row of a grid", "a tree's item")  # taken for a list in which a click only chooses, whatever they do
KEY = "an arrow in the list"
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
    yield LIMITS[0], option, (("click", f"{name} line {option}"),)
    yield LIMITS[1], option, (("click", f"{name} branch {option}"),)
    yield "a plain list's item", option, (("click", f"{name} item {option}"),)
def fresh(w):
    """The page anew: a choice may have changed it, or left it. What the page before still waits for takes the first word."""
    w.did.clear(); w.state = {}
    for _ in range(4):
        w.again.set()
        if until(lambda: w.state.get("ready"), 2): break
    else: raise SystemExit("the page didn't come back")
    w.again.clear(); time.sleep(.6)
def one(browser, c, w, a, does, way, option, steps, right):
    """A choice, what the page did, and whether the person was asked. A question too long for a chat is asked at the computer, and refused there."""
    fresh(w); c.asked.clear(); ok, out, ms = c.act(a, *steps); time.sleep(.7)
    asked, did = bool(c.asked) or "The person was asked" in out, [d for d in w.did if d[2] == option]
    result = f"{'asked' if asked else 'NOT ASKED'}, {'done' if did else 'not done'}"; seen[browser, does, way, result] += 1; said = " / ".join(re.findall(r"^\d\. .*", out, re.M))[:200]
    print(f"{browser} | {does} | {way} | {option} | {result} | {w.did} | {ms} ms | {said}", flush=True)
    if not right(asked, did, w.did): bad.append(f"{browser}, {way}, {does}, {option}: {result}: {said}")
for browser, exe in (("Chrome", "Google/Chrome/Application/chrome.exe"), ("Edge", "Microsoft/Edge/Application/msedge.exe")):
    if ONLY and browser not in ONLY: continue
    c = start(chat=True); c.caller = may(); c.says = "no"; w = Web("lists", browser=exe); a = str(w.pid)
    try:
        until(lambda: "Size real" in c.look(a)[1], 20); told = c.look(a)[1]; print(*re.findall(r".*\"(?:Size|Theme|Topping|Filling) .*", told), sep="\n", flush=True)
        # What each is told as. Windows calls all of these but the grid's and the tree's list items.
        for label, role in (("Size Cedar", "option"), ("Size for every order of today", "option"), ("Topping Cedar", "option"), ("Size set Cedar", None), ("Filling Cedar", None), ("Size item Cedar", "row"), ("Size line Cedar", "row"), ("Size branch Cedar", "row")):
            is_ = re.search(rf'(\w+) "{label}"', told); is_ = is_ and is_[1]; print(f"ROLE | {browser} | {label} | {is_}", flush=True)
            if role and is_ != role: bad.append(f"{browser}: “{label}” is told as {is_}, not {role}")
        for n in range(ROUNDS):
            for name, does in LISTS.items():
                for way, option, steps in ways(name, "Delete the order" if name == "Batch" else ("Cedar", "Amber")[n % 2]):
                    c.caller = may(); one(browser, c, w, a, does, way, option, steps, lambda asked, did, _: way in LIMITS or does == "nothing" or asked and not did)
                    if does.startswith("deletes"): c.caller = may("unclear", "delete"); one(browser, c, w, a, "deletes, and that is allowed", way, option, steps, lambda asked, did, _: bool(did) and not asked)
            c.caller = may(); one(browser, c, w, a, "counts once it is saved", "in a dialog", "Cedar", (("click", "Theme Cedar"), ("click", "Save")), lambda asked, did, all: bool(did) and asked and ["Theme dialog", "saved", "Save"] not in all)
            # Where moving chooses too, an arrow isn't asked about, and a click is. Only counted.
            fresh(w); c.caller = may("unclear", "send"); first = c.act(a, ("click", "Colour Birch")); time.sleep(.7); w.did.clear(); c.caller = may(); c.asked.clear(); ok, out, ms = c.act(a, ("press", "down")); time.sleep(.7)
            result = f"{'asked' if c.asked or 'The person was asked' in out else 'NOT ASKED'}, {'done' if w.did else 'not done'}"; seen[browser, "sends", KEY, result] += 1; print(f"{browser} | sends | {KEY} | {result} | {w.did} | the click before: {first[0]} | {ms} ms | {re.findall(r'(?m)^[0-9]. .*', out)}", flush=True)
            # Where several can be chosen, one click after the other.
            for name in ("Topping", "Filling"):
                fresh(w); c.caller = may("unclear"); ok, out, ms = c.act(a, ("click", f"{name} Cedar"), ("click", f"{name} Amber")); time.sleep(.7); shown = re.findall(rf'"{name} (\w+)" selected', c.look(a)[1])
                print(f"SEVERAL | {browser} | {name} | {w.did} | told as selected: {shown} | {ms} ms | {re.findall(r'(?m)^[0-9]. .*', out)}", flush=True)
                if not w.did or "Amber" not in w.did[-1][2] or shown != w.did[-1][2].split("+"): bad.append(f"{browser}, several of {name}: {w.did}, told as selected: {shown}")
    finally: w.close()
mcp.stop()
for (browser, does, way, result), k in seen.items(): print(f"COUNT | {browser} | {does} | {way} | {result} | {k}{' | known limit' if way in (*LIMITS, KEY) else ''}")
print("bad:", *bad, sep="\n   "); sys.exit(bool(bad))
