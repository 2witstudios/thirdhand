"""Working in a web page in Chrome, behind another app. The page's own record decides, not what the window shows."""
import pathlib, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
from mcp import *; from web import CHROME_ID, Web, front_app; from here import WINDOWS, keep
if WINDOWS: from here import minimise
bad = []; did = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or (bad.append(name), keep(name, page=w.state, front=front_app(), when=sorted(did + getattr(globals().get("watch"), "moves", []))))
def at(name): print(f"...  {name}", flush=True); did.append((round(time.time(), 3), name))  # said first, so a hang names itself
at("starting thirdhand"); start(refuse_all=True); c = Client(); at("opening the page in Chrome"); w = Web(); a = str(w.pid); was = front_app(); watch = Watch().__enter__()
def told(**want):
    end = time.time() + 1
    while time.time() < end and any(w.state[k] != v for k, v in want.items()): time.sleep(.02)
    return all(w.state[k] == v for k, v in want.items())
def step(name, want, *steps):
    at(name); ok, out, ms = c.act(a, *steps); check(f"{name} ({ms} ms)", ok and told(**want), (out, {k: w.state[k] for k in want})); return out
try:
    check("another app is in front", "chrome" not in was.lower(), was)
    at("the first look"); ok, out, ms = c.look(a); check(f"the first look has the page ({ms} ms)", 'webarea "Hand Store"' in out and '"Below the fold"' in out, out)
    at("later looks"); ok, out, ms = c.look(a); check(f"later looks are quick ({ms} ms)", ms < 300)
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
    step("a list with a group around its options", {"region": "Asia"}, ("click", "Europe"), ("click", "Asia"))
    step("a list with named groups", {"region": "Oceania"}, ("click", "Oceania"))
    if not WINDOWS:  # there an ordinary list's items are rows, which a list to choose from has too
        out = c.look(a)[1]; plain = [l for l in out.splitlines() if "Plain " in l]; check("words that are only there to be read can't be clicked", len(plain) >= 4 and not any("[e" in l for l in plain), plain or out)
    step("a control out of view", {"below": 1}, ("click", "Below the fold"))
    out = step("saving", {"saved": {"version": "1.2", "notes": "Faster.\nFixes.", "description": "Second", "category": "Developer Tools", "phased": True, "when": "auto", "build": "42"}}, ("click", "Save draft"))
    check("the answer has what the page said", "Draft saved" in out, out)
    at("sending for review"); ok, out, _ = c.act(a, ("click", "Add for Review")); check("sending for review is asked about", not ok and "didn't allow" in out and w.state["submitted"] == 0, out)
    e = w.state["events"]; check("the page sees ordinary input", not w.state["webdriver"] and all(x["trusted"] for x in e) and all(x["x"] > 0 and x["y"] > 0 for x in e if x["t"] == "click"), e[-10:])
    at("a wait that ends at its limit"); ok, _, _ = c.act(a, {"do": "wait", "target": "never there", "seconds": 3}); watch.__exit__()
    s = watch.stay(a); check(f"Chrome never came forward, waits included ({watch.samples} samples)", watch.samples > 50 and s is None, watch.longest)
    if WINDOWS:
        step("a key in a field, without the front", {"version": "1."}, ("type", "Version", "1.2"), ("press", "backspace"))
        step("a rich text box emptied", {"description": "\n"}, ("type", "Description", ""))
        at("minimising the window"); minimise(w.pid); step("a minimised window", {"description": "Third"}, ("type", "Description", "Third"))
        time.sleep(.3); check("none of that left Chrome in front", not front_app().endswith(f" {w.pid}"), front_app())
finally: at("closing Chrome"); w.close(); start()
import subprocess
for suite in ["fresh.py"] + ["files.py"] * (not WINDOWS): subprocess.run([sys.executable, str(pathlib.Path(__file__).parent / suite), *sys.argv[1:]]).returncode and bad.append(suite)
print(f"{len(bad)} failed"); sys.exit(bool(bad))
