"""Someone types in the app in front while an agent fills in a form behind it. Neither may get the other's text.
Opens a window that takes the front and the keyboard: only for a machine nobody is using, so it runs in CI or with --nobody-here."""
import json, os, pathlib, subprocess, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import here
from here import APP, OUT, WINDOWS
from mcp import Client, start
if not ("CI" in os.environ or "--nobody-here" in sys.argv): sys.exit("this takes the front and the keyboard. Run it in CI, or with --nobody-here")
STATE = OUT / "typing-state.json"; WANT = {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team yearly", "newsletter": True}
start(refuse_all=True); c = Client(); bad = []
def fixture():
    here.close(APP); time.sleep(.3); STATE.unlink(missing_ok=True); here.app_up(APP, "form", STATE); end = time.time() + 15
    while not STATE.exists() or "button" not in c.look(APP)[1]:
        if time.time() > end: sys.exit("the fixture didn't open: " + c.look(APP)[1])
        time.sleep(.05)
def beside(how, work):
    """The witness types (gap, pause, lead, seconds) while `work` goes on; gives (right, said, ms, out)."""
    gap, pause, lead, seconds = how
    w = subprocess.Popen([here.WITNESS, *map(str, (seconds, gap, pause))], stdout=subprocess.PIPE, text=True); began = w.stdout.readline().strip()
    if began != "typing": w.wait(); return True, {"typed": "", "arrived": "", "front": [began or "it ended at once"]}, 0, ""
    time.sleep(lead)
    ok, out, ms = work(); said = json.loads(w.stdout.readline()); w.wait(); return ok, said, ms, out
# What hosted machines open by themselves, such as a window that says WSL needs an update.
STRANGERS = {"windowsterminal.exe", "hosted-compute-agent", "hosted-compute-agent.exe"}
def idle(said):
    """Whether the witness didn't type, or not all the time, for a reason that isn't ours. Then a try
    says nothing about keys. If an app of ours was in front as well, it counts."""
    others = set(said.get("front", [])) - {""}; return not said["typed"] or bool(others) and others <= STRANGERS
def check(name, runs, work, *how, keys):
    """As many tries as asked for with a witness that types, and up to three more in place of those where it didn't."""
    got, without = [], 0
    while len(got) < runs and without <= 3:
        g = beside(how, work)
        if g[0] and idle(g[1]): without += 1; print(f"     the witness didn't type, so this try doesn't count: {g[1]}", flush=True)
        else: got.append(g)
    if len(got) < runs: bad.append(name); here.keep(name, seen=got); print(f"FAIL {name}: the witness didn't type in {without} tries, so this says nothing about keys", flush=True); return
    typed = [g[1] for g in got]
    wrong, lost = [g for g in got if not g[0]], [t for t in typed if t["typed"] != t["arrived"]]; ok = not wrong and (not keys or not lost)
    print("ok  " if ok else "FAIL", f"{name}: {runs - len(wrong)} of {runs} forms right, {runs - len(lost)} of {runs} times every key arrived ({sorted(g[2] for g in got)} ms)", flush=True)
    if not ok: bad.append(name); here.keep(name, seen=got); print("     saw:", [(g[1], g[3][:300]) for g in wrong[:2]] or lost[:2])
def form(*first):
    fixture()
    ok, out, ms = c.act(APP, *first, ("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "yearly"), ("click", "Newsletter"), ("click", "Continue"), ("wait", "Create customer"), ("click", "Create customer"))
    state = json.loads(STATE.read_text("utf-8")); return ok and state == WANT, f"{state} {out}", ms
def left(ready=[]):
    """A pop-up is clicked and nothing chosen: is the person's keyboard still theirs?"""
    ok, out, ms = c.act(APP, ("type", "Full name", "Ada"), ("click", "Plan")); time.sleep(2)
    look = c.look(APP)[1]; return ok and '"Full name" = "Ada"' in look and '"Plan" = "Free"' in look, out + look, ms
if WINDOWS:
    # A window that has just come to the front, as hosted machines open them, mustn't keep the witness from typing.
    other = subprocess.Popen(["conhost.exe", "cmd.exe"], startupinfo=subprocess.STARTUPINFO(dwFlags=1, wShowWindow=1)); time.sleep(1); was = here.front_app()
    said = beside((.08, .08, 0, 1), lambda: (True, "", 0))[1]; other.terminate(); fine = len(said["typed"]) > 5 and said["typed"] == said["arrived"]
    print("ok  " if fine else "FAIL", f"the witness types though another window was in front ({was}): {said}", flush=True); fine or bad.append("the witness")
check("typing with pauses", 5, form, .08, 1.6, 1, 8, keys=True)
check("typing without a pause", 5, form, .06, .06, 0, 4, keys=False)
def opened(): fixture(); return left()
check("typing on after a pop-up was clicked", 5, opened, .08, .4, 0, 5, keys=WINDOWS)
here.close(APP); STATE.unlink(missing_ok=True)
if WINDOWS:
    from web import Web
    w = Web(); a = str(w.pid); n = 0
    def page():
        global n; n += 1; want = {"version": f"1.{n}", "notes": f"Faster.\nFixes {n}.", "description": f"Run {n}.\nÜber alles", "category": ("Utilities", "Developer Tools")[n % 2], "build": ("41", "43")[n % 2]}
        ok, out, ms = c.act(a, ("type", "Version", want["version"]), ("type", "What's new", want["notes"]), ("type", "Description", want["description"]), ("choose", "Category", want["category"]), ("choose", "Build", want["build"]), ("click", "Save draft")); time.sleep(.5)
        held = {k: (w.state["saved"] or {}).get(k) for k in want}; return ok and held == want, f"{held} {out}", ms
    try:
        c.look(a); check("typing while a page is filled in", 5, page, .08, .4, 0, 7, keys=True)
        check("the same without a pause", 5, page, .04, .04, 0, 5, keys=True)
    finally: w.close()
start(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
