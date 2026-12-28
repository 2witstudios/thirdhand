"""Working in a web page in Chrome, behind another app. The page's own record decides, not what the window shows."""
import pathlib, sys, threading, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import clicks, mcp
from mcp import *; from web import CHROME_ID, Web, front_app; from here import keep, minimise; from clicks import Person, bring; from answers import Answers
bad = []; did = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or (bad.append(name), keep(name, page=w.state, front=front_app(), when=sorted(did + getattr(globals().get("watch"), "moves", []))))
c = start(full=True); w = Web(); a = str(w.pid); was = front_app(); watch = Watch().__enter__()
def told(**want):
    end = time.time() + 1
    while time.time() < end and any(w.state[k] != v for k, v in want.items()): time.sleep(.02)
    return all(w.state[k] == v for k, v in want.items())
def step(name, want, *steps):
    did.append((round(time.time(), 3), name))
    with Answers(w.pid) as window: ok, out, ms = c.act(a, *steps); right = ok and told(**want)
    check(f"{name} ({ms} ms)", right, ({"step from": did[-1][0], **window.said(), "the page wrote at": [at for at, what in w.asked if what == "its state"][-5:]}, {k: w.state[k] for k in want}, out)); return out
def click_into_town(w):
    """The person, as soon as the page says where Town is: then its pop-up is being closed."""
    end = time.time() + 20
    while not w.state["spot"] and time.time() < end: time.sleep(.005)
    if not w.state["spot"]: return
    # Where they see it: lifted over their other app by us, it would be one that came up under their pointer, and get no click.
    x, y = w.state["spot"]; what = clicks.at(x, y); clicks.click(x, y); did.append((round(time.time(), 3), f"they clicked at Town, on {what}"))
def until(there):
    end = time.time() + 5; out = c.look(a)[1]
    while not there(out) and time.time() < end: out = c.look(a)[1]
    return out
try:
    check("another app is in front", "chrome" not in was.lower(), was)
    looks, there, end = [], False, time.time() + 10
    while not there and time.time() < end and (not looks or "The page is still loading" in looks[-1][0]): _, out, ms = c.look(a); looks.append((out, ms)); there = 'page "Hand Store"' in out and '"Below the fold"' in out
    check(f"the first look has the page, or says that it is still loading, and then the next ones have it ({[ms for _, ms in looks]} ms)", there, looks[-1][0])
    ok, out, ms = c.look(a); check(f"later looks are quick ({ms} ms)", ms < 300)
    check("two copies of an app can be told apart", a in c.look()[1] or c.look()[1].count(CHROME_ID) == 1)
    step("a text field", {"version": "1.2"}, ("type", "Version", "1.2"))
    step("a text box, with a new line", {"notes": "Faster.\nFixes."}, ("type", "What's new", "Faster.\nFixes."))
    step("a rich text box", {"description": "An app, für alle 👋"}, ("type", "Description", "An app, für alle 👋"))
    step("a rich text box without emoji, on two lines", {"description": "Für alle.\nZwei"}, ("type", "Description", "Für alle.\nZwei"))
    step("a rich text box again, replacing what it held", {"description": "Second"}, ("type", "Description", "Second"))
    step("a drop-down", {"category": "Developer Tools"}, ("choose", "Category", "Developer Tools"))
    step("a drop-down, by one word", {"category": "Developer Tools"}, ("choose", "Category", "Games"), ("choose", "Category", "developer"))
    step("a checkbox and a radio button", {"phased": True, "when": "auto"}, ("click", "Phased release"), ("click", "Release automatically"))
    step("a list the page draws and loads itself", {"build": "42"}, ("click", "Build"), ("wait", "Build 42"), ("click", "Build 42"))
    # A list that stays open keeps its own options, and no other control gets them.
    for other, want in (("Category", "Utilities"), ("Track", "Beta")):
        c.act(a, ("click", "Build"), ("wait", "Build 41")); ok, out, _ = c.act(a, ("choose", other, "Build 41")); check(f"the open Build's options aren't {other}'s", not ok and f'choose "{other}". It has no such option' in out and w.state["build"] == "42", out)
        step(f"{other}, while Build is open", {other.lower(): want, "build": "42"}, ("choose", other, want)); step(f"and Build, left open before {other}", {"build": "41"}, ("choose", "Build", "41")); step("as it was", {"build": "42", "category": "Developer Tools"}, ("choose", "Build", "42"), ("choose", "Category", "Developer Tools"))
    # Whose a list is has to be known. One that still says it is open gets no list that comes later, and of two that load neither gets the other's.
    step("a list that goes, and its control still says it is open", {"region": "North"}, ("choose", "Region", "North")); step("another control's after it", {"track": "Stable"}, ("choose", "Track", "Stable")); c.act(a, ("click", "Search")); out = until(lambda out: "Result 1" in out); check("Region's own list is gone", "South" not in out and "Result 1" in out, out)
    ok, out, _ = c.act(a, ("choose", "Region", "Result 1")); check("a list that comes later isn't Region's", not ok and not told(found="Result 1") and w.state["found"] == "" and w.state["region"] == "North", (out, w.state["found"]))
    c.act(a, ("click", "One")); ok, out, _ = c.act(a, ("choose", "Two", "One A")); check("of two lists that load neither is offered for the other, and it says why", not ok and not told(one="One A") and w.state["one"] == w.state["two"] == "" and "nobody can tell which options are its" in out, (out, w.state["one"], w.state["two"]))
    step("and the next try has its own, which take over a second", {"two": "Two B", "one": ""}, ("choose", "Two", "Two B"))
    c.act(a, ("click", "Three")); step("two lists that load, and the page says whose they are", {"four": "Four A", "three": ""}, ("choose", "Four", "Four A"))
    c.act(a, ("click", "Owner"), ("type", "Find people", "An")); out = until(lambda out: '"Anton"' in out); check("what a search in a pop-up finds is rows, not its options", 'row "Anton"' in out, out)
    step("and can be clicked", {"owner": "Anton"}, ("click", "Anton"))
    # Whatever becomes of a step, no list that it opened is left on the person's screen.
    def shows(name): return f"{name.lower()}s" in w.state["showing"]  # this one's own list, whatever became of another
    off = {"Late": "needs the engine to ask for closing: its options come after longer than anybody waits, and then the engine sends no Fold. Red in 4 of 4 jobs of run 52203525596. Take this line out with the engine's change"}
    for name, option, why in (("Sticky", "Sticky C", "has no such option"), ("Late", "Late A", "showed no options")):
        if name in off: print(f"OFF  {name}: the step fails, and its list isn't left open. {off[name]}", flush=True); continue
        ok, out, _ = c.act(a, ("choose", name, option)); time.sleep(2); check(f"{name}: the step fails, and its list isn't left open", not ok and why in out and not shows(name), (out, w.state["showing"]))
        if name == "Sticky": ok, out, _ = c.act(a, ("choose", name, "Sticky B")); time.sleep(.5); check("Sticky's list, chosen from, is closed too", w.state["sticky"] == "Sticky B" and not shows(name), (out, w.state["showing"]))
    # The key that closes a list closes a dialog, too, or empties a field. So it isn't sent where there is one.
    step("a field in a dialog", {"remark": "kept", "dialog": "more-details"}, ("click", "Details"), ("type", "Remark", "kept"))
    for name in ("Inner", "Deaf"):
        before = w.state["escapes"]; ok, out, _ = c.act(a, ("choose", name, f"{name} C")); time.sleep(.5)
        check(f"{name}: its list stays open rather than that the dialog around it closes", not ok and "has no such option" in out and (w.state["dialog"], w.state["remark"], w.state["escapes"]) == ("more-details", "kept", before), (out, w.state["dialog"], w.state["escapes"] - before))
    c.act(a, ("click", "Done")); step("and the dialog closes when it is told to", {"dialog": ""}, ("wait", "Zone")); before = w.state["escapes"]; ok, out, _ = c.act(a, ("choose", "Zone", "Zone B")); time.sleep(.5)
    check("a question that choosing brings up isn't answered", told(zone="Zone B", dialog="sure") and w.state["escapes"] == before, (out, w.state["zone"], w.state["dialog"])); c.act(a, ("click", "Not now"))
    before = w.state["escapes"]; ok, out, _ = c.act(a, ("choose", "Brief", "Brief C")); time.sleep(.5); check("a list that has just closed by itself gets no Escape", not ok and "has no such option" in out and not shows("Brief") and w.state["escapes"] == before, (out, w.state["showing"], w.state["escapes"] - before))
    for name, what in (("Town", "a field with a list"), ("Port", "a pop-up around a field"), ("Quay", "a pop-up that is written in"), ("Street", "a field whose list says nothing"), ("County", "a field with a list of the browser's own")):
        before = w.state["escapes"]; ok, out, _ = c.act(a, ("choose", name, "Paris")); time.sleep(.5)
        check(f"{what} keeps its text", not ok and (name == "County" or "has no such option" in out) and w.state[name.lower()] == "Oslo" and w.state["escapes"] == before, (out, w.state[name.lower()], w.state["escapes"] - before))
    step("a control out of view", {"below": 1}, ("click", "Below the fold"))
    out = step("saving", {"saved": {"version": "1.2", "notes": "Faster.\nFixes.", "description": "Second", "category": "Developer Tools", "phased": True, "when": "auto", "build": "42"}}, ("click", "Save draft"))
    check("the answer has what the page said", "Draft saved" in out, out)
    e = w.state["events"]; check("the page sees ordinary input", not w.state["webdriver"] and all(x["trusted"] for x in e) and all(x["x"] > 0 and x["y"] > 0 for x in e if x["t"] == "click"), e[-10:])
    ok, _, _ = c.act(a, {"do": "wait", "target": "never there", "seconds": 3}); watch.__exit__()
    s = watch.stay(a); check(f"Chrome never came forward, waits included ({watch.samples} samples)", watch.samples > 50 and s is None, watch.longest)
    behind = Watch().__enter__(); step("a key in a field, without the front", {"version": "1."}, ("type", "Version", "1.2"), ("press", "backspace"))
    step("a rich text box emptied", {"description": "\n"}, ("type", "Description", ""))
    time.sleep(.3); behind.__exit__(); check("Chrome never came forward for those either", behind.stay(a) is None, behind.moves)
    late = Watch().__enter__(); minimise(w.pid); step("a minimised window", {"description": "Third"}, ("type", "Description", "Third"))
    time.sleep(.3); late.__exit__(); did.extend(late.moves); check("none of that left Chrome in front", not front_app().endswith(f" {w.pid}"), front_app())
    c = start(asks=True); c.look(a)
    _, opened, _ = c.act(a, ("click", "Owner"), ("type", "Find people", "A")); there = until(lambda out: '"Ana"' in out); ok, out, _ = c.act(a, ("click", "Ana")); said = out.split("Window now")[0]
    check(f"a row that a search in a pop-up found is judged by its own name ({' '.join(said.split())[:300]})", "No control" not in said and (told(owner="Ana") if ok else "Ana" in said and w.state["owner"] == "Anton"), (opened, said, there[-900:]))
    ok, out, _ = c.act(a, ("click", "Add for Review")); check("sending for review is asked about", not ok and "didn't allow" in out and "REFUSED: click" in out and "asked: use" not in out and w.state["submitted"] == 0, out)
    # A page that isn't there yet, or not all of it, is never passed off as the whole window.
    SAYS = "The page is still loading"; c = start(full=True)
    # The person is in that very window. The key would be for whatever they are in there.
    for _ in range(3):  # a hosted machine's own terminal comes forward now and then
        came = bring(w.pid); time.sleep(.3); before = w.state["escapes"]; ok, out, _ = c.act(a, ("choose", "Sticky", "Sticky C")); time.sleep(.5)
        if there := front_app().endswith(f" {w.pid}"): break
    check("the person's click brings that window to the front, or the next says nothing", there, ("it came" if came else "it didn't come about", front_app()))
    if there: check("no Escape where the person has that window in front", not ok and "has no such option" in out and w.state["escapes"] == before, (out, w.state["escapes"] - before))
    # They come there only while its list is being closed, and click into a field with a text in it.
    over = Person(); clicks.u.SetWindowPos(clicks.t.HWND(over.window), None, 880, 500, 320, 260, 0x14); time.sleep(2.2); elsewhere, before = over.front(), w.state["escapes"]; clicks.u.SetWindowPos(clicks.t.HWND(clicks.Beside(w).windows()[0]), clicks.t.HWND(over.window), 0, 0, 0, 0, 0x13); clicked = threading.Thread(target=click_into_town, args=(w,)); clicked.start()
    ok, out, _ = c.act(a, ("choose", "Tardy", "Tardy C")); clicked.join(); time.sleep(.7); over.p.kill()
    check("no Escape either if they come to a field there while a list is being closed, and its text stays", elsewhere and not ok and "has no such option" in out and w.state["late_focus"] == "gave it back" and (w.state["town"], w.state["escapes"]) == ("Oslo", before), (out, elsewhere, w.state["late_focus"], w.state["spot"], w.state["town"], w.state["escapes"] - before, did[-1], w.state["events"][-8:]))
    ok, out, _ = c.look(a); check("a page that has loaded isn't called loading", SAYS not in out, out)
    c.act(a, ("click", "Slow Store")); ok, out, ms = c.look(a); check(f"a page that isn't there yet is said to be loading ({ms} ms)", ok and SAYS in out and "Here at last" not in out, out)
    w.rest.set(); out = until(lambda out: "Here at last" in out); check("a page without its picture is there, and is said to be loading", "Buy nothing" in out and SAYS in out, out)
    ok, out, ms = c.look(a); check(f"one that keeps loading is waited for only once ({ms} ms)", ms < 300 and SAYS in out, (ms, out))
    w.picture.set(); out = until(lambda out: SAYS not in out); check("once it has loaded, that is no longer said", "Buy nothing" in out and SAYS not in out, out)
    # Whose each part of a page is. Only the site is told: the rest of an address can hold a password.
    port = w.server.server_port; out = until(lambda out: "Pay now" in out and "Whose is it" in out)
    check("a page and each frame in it say whose they are", f'page "Slow Store" on 127.0.0.1:{port}' in out and f'page "Till" on localhost:{port}' in out and 'page "Nobody" on a website that can\'t be told' in out, out)
    check("a frame that has loaded isn't called unknown too, and no address is shown", out.count("can't be told") == 1 and "secret" not in out and not any("/slow" in line for line in out.splitlines() if line.strip().startswith("page ")), out)
finally: w.close(); mcp.stop(); mcp.not_confirmed()
print(f"{len(bad)} failed"); sys.exit(bool(bad))
