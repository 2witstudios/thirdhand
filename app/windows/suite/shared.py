"""The person works in one window of Chrome and the agent in another. All windows of a Chrome share one keyboard focus: given to a
control of the agent's page, it takes what the person types. So none of their letters may get there, no Return that sends a form off
and no Space that presses a button, and their window stays in front. With another app in front the page gets its focus. Takes the mouse and the keyboard."""
import os, pathlib, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks, mcp
from mcp import start
from web import Web
if not ("CI" in os.environ or "--nobody-here" in sys.argv): sys.exit("this takes the front and the keyboard. Run it in CI, or with --nobody-here")
bad = []; c = start(full=True); w = Web(); a = str(w.pid)
def check(name, good, saw=""): print("ok  " if good else "FAIL", name, *([] if good else [f"\n     saw: {str(saw)[:1200]}"]), flush=True); good or bad.append(name)
def became(key, want):
    end = time.time() + 1
    while w.state.get(key) != want and time.time() < end: time.sleep(.02)
    return w.state.get(key) == want
# What works without the focus: the step, and what the page then says.
WAYS = {
    "a field": lambda n: (("type", "Version", f"1.{n}"), "version", f"1.{n}"),
    "a text box": lambda n: (("type", "What's new", f"Faster.\nFixes {n}."), "notes", f"Faster.\nFixes {n}."),
    "a field of a form": lambda n: (("type", "Phrase", f"Hello {n}"), "phrase", f"Hello {n}"),
    "a field emptied": lambda n: (("type", "Phrase", ""), "phrase", ""),
    "a button": lambda n: (("click", "Add for Review"), "submitted", w.state["submitted"] + 1),
    "a tick box": lambda n: (("click", "Phased release"), "phased", not w.state["phased"]),
    "a radio button": lambda n: (("click", ("Release automatically", "Release manually")[n % 2]), "when", ("auto", "manual")[n % 2]),
}
LEFT, SETS = "may not have noticed that a field was left", ("a field", "a text box", "a field of a form", "a field emptied")
# What doesn't is refused. A list that the page draws needs no focus, but could be the person's: it waits until they pause (`beside.py`).
WHY = {"a list the page draws": "the person is busy in this browser"}
NEVER = {
    "a list the page draws": (("choose", "Four", "Four A"),),
    "a rich text box": (("type", "Description", "Hello"),),
    "the cursor in a field": (("click", "Version"),),
    "a key after that": (("press", "backspace"),),
    "a real drop-down": (("choose", "Category", "Utilities"),),
}
PEOPLE = {"clicks": lambda: clicks.Beside(w), "types letters": lambda: clicks.Types(w, 0x45), "presses Return and Space": lambda: clicks.Types(w, 0x0D, 0x20)}
try:
    c.look(a); pressed = 0
    for who, person in PEOPLE.items():
        with person() as p:
            for name, way in WAYS.items():
                wrong, had, keys = [], len(p.away), w.state["keys"]
                for n in range(3):
                    step, key, want = way(n); ok, out, ms = c.act(a, step); time.sleep(.4); pressed += name == "a button"
                    if not (ok and became(key, want) and (LEFT in out) == (name in SETS)): wrong.append((step, w.state.get(key), out[:500]))
                check(f"who {who}: {name} is set from behind, 3 of 3, and the answer says if the page may not have noticed", not wrong, wrong)
                check(f"who {who}: {name} takes no key of theirs, and their window stays in front", w.state["keys"] == keys and len(p.away) == had, (w.state["keys"] - keys, p.away[had:], w.state["events"][-8:]))
            for name, steps in NEVER.items():
                had, keys, before = len(p.away), w.state["keys"], [w.state[k] for k in ("version", "description", "category", "four")]; ok, out, ms = c.act(a, *steps); time.sleep(1)
                check(f"who {who}: {name} is refused, and the step says why ({ms} ms)", not ok and (WHY.get(name, "another window of that browser") in out or name == "a key after that" and "The person was in that window last" in out) and before == [w.state[k] for k in ("version", "description", "category", "four")], out)
                check(f"who {who}: {name} takes no key of theirs either", w.state["keys"] == keys and len(p.away) == had, (w.state["keys"] - keys, p.away[had:], w.state["events"][-8:]))
            check(f"who {who}: they were at it all the while ({p.clicks} times)", p.clicks > 20, p.clicks); p.on = False; p.thread.join()
        time.sleep(.5)
    # With another app in front the page hears that a field is entered and left, as it does from a person: some check or save then.
    over = clicks.Person()
    try:
        for n in range(3):
            front, had = over.front(), len(w.state["heard"]); ok, out, ms = c.act(a, ("type", "Version", f"2.{n}"), ("type", "Phrase", f"Bye {n}")); became("phrase", f"Bye {n}"); time.sleep(.3); heard = w.state["heard"][had:]
            check(f"another app in front, {n + 1}: the page hears the field entered and left", front and ok and w.state["version"] == f"2.{n}" and [h for h in heard if h.endswith(" version")] == ["focusin version", "focusout version"], (front, heard, out[:500]))
            check(f"another app in front, {n + 1}: nothing is said of a page that may not have noticed, and that app stays in front", LEFT not in out and clicks.u.GetForegroundWindow() == over.window, out[:800])
    finally: over.p.kill()
    check("no Return of theirs sent the form off, and no Space pressed the button", w.state["sent"] == 0 and w.state["submitted"] == pressed, (w.state["sent"], w.state["submitted"], pressed))
finally: w.close()
mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
