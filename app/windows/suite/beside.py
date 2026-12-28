"""Someone types in the app in front while an agent fills in a form behind it. Neither may get the other's text.
Opens a window that takes the front and the keyboard: only for a machine nobody is using, so it runs in CI or with --nobody-here."""
import ctypes, itertools, json, os, pathlib, subprocess, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import here
import mcp
from here import APP, OUT
from mcp import start
if not ("CI" in os.environ or "--nobody-here" in sys.argv): sys.exit("this takes the front and the keyboard. Run it in CI, or with --nobody-here")
STATE = OUT / "typing-state.json"; WANT = {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team yearly", "newsletter": True}
c = start(full=True); bad = []
def fixture():
    here.close(APP); time.sleep(.3); STATE.unlink(missing_ok=True); here.app_up(APP, "form", STATE); end = time.time() + 15
    while not STATE.exists() or "button" not in c.look(APP)[1]:
        if time.time() > end: sys.exit("the fixture didn't open: " + c.look(APP)[1])
        time.sleep(.05)
def front():
    """The kind of window in front."""
    name = ctypes.create_unicode_buffer(200); u = ctypes.windll.user32; u.GetForegroundWindow.restype = ctypes.c_void_p
    u.GetClassNameW(ctypes.c_void_p(u.GetForegroundWindow()), name, 200); return name.value
u = ctypes.windll.user32; u.FindWindowExW.restype = ctypes.c_void_p
def beside(how, work):
    """The witness types (gap, pause, lead, seconds) while `work` goes on; gives (right, said, ms, out)."""
    gap, pause, lead, seconds = how
    w = subprocess.Popen([here.WITNESS, *map(str, (seconds, gap, pause))], stdout=subprocess.PIPE, text=True); w.stdout.readline(); since, had = time.time(), front()
    with here.Watch() as watch:
        time.sleep(lead); began = time.time(); ok, out, ms = work(); worked = [round((t - since) * 1000) for t in (began, time.time())]
        said = json.loads(w.stdout.readline()); said |= {"front": had, "came": here.came_up(watch.moves, since), "worked": worked}
    w.wait(); return ok, said, ms, out
def check(name, runs, work, *how, keys):
    got = [beside(how, work) for _ in range(runs)]; typed = [g[1] for g in got]; here.astray(name, typed)
    wrong, lost = [g for g in got if not g[0]], [t for t in typed if t["typed"] != t["arrived"]]; ok = not wrong and all(t["typed"] for t in typed) and (not keys or not lost)
    print("ok  " if ok else "FAIL", f"{name}: {runs - len(wrong)} of {runs} forms right, {runs - len(lost)} of {runs} times every key arrived ({sorted(g[2] for g in got)} ms)", flush=True)
    if not ok: bad.append(name); here.keep(name, seen=got); print("     saw:", [(g[1], g[3][:300]) for g in wrong[:2]] or lost[:2] or [f"typed nothing; in front when it began: {t['front']}" for t in typed if not t["typed"]])
def form(*first):
    fixture()
    ok, out, ms = c.act(APP, *first, ("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "yearly"), ("click", "Newsletter"), ("click", "Continue"), ("wait", "Create customer"), ("click", "Create customer"))
    state = json.loads(STATE.read_text("utf-8")); return ok and state == WANT, f"{state} {out}", ms
def left(ready=[]):
    """A pop-up is clicked and nothing chosen: is the person's keyboard still theirs?"""
    ok, out, ms = c.act(APP, ("type", "Full name", "Ada"), ("click", "Plan")); time.sleep(2)
    look = c.look(APP)[1]; return ok and '"Full name" = "Ada"' in look and '"Plan" = "Free"' in look, out + look, ms
from web import Web
w = Web(); a = str(w.pid); n = 0
def page():
    global n; n += 1; want = {"version": f"1.{n}", "notes": f"Faster.\nFixes {n}.", "description": f"Run {n}.\nÜber alles", "category": ("Utilities", "Developer Tools")[n % 2], "build": ("41", "43")[n % 2]}
    ok, out, ms = c.act(a, ("type", "Version", want["version"]), ("type", "What's new", want["notes"]), ("type", "Description", want["description"]), ("choose", "Category", want["category"]), ("choose", "Build", want["build"]), ("click", "Save draft")); time.sleep(.5)
    held = {k: (w.state["saved"] or {}).get(k) for k in want}; return ok and held == want, f"{held} {out}", ms
try:
    import clicks; c.look(a)
    # The person works in another window of that very Chrome. A real drop-down can't be mistaken for anybody else's list, that of "Build" can.
    def choose(name, option):
        before = w.state["events"], w.state["category"], w.state["build"]; ok, out, ms = c.act(a, ("choose", name, option)); time.sleep(1); return ok, out, ms, before != (w.state["events"], w.state["category"], w.state["build"])
    def says(name, good, saw): print("ok  " if good else "FAIL", name, *([] if good else [saw]), flush=True); good or bad.append(name)
    c = start(full=True); c.look(a)
    with clicks.Beside(w) as person:
        for option in ("Utilities", "Games", "Developer Tools") * 8:
            ok, out, ms, _ = choose("Category", option); says(f"a drop-down is chosen from while they click in another window of that Chrome ({ms} ms, {person.clicks} clicks)", ok and w.state["category"] == option and ms < 2000, (w.state["category"], out[:600]))
        print("AWAY after the drop-downs:", person.away, flush=True)
        for name in ("Build", "Street", "Build"):
            ok, out, ms, did = choose(name, "Build 42"); says(f"{name}: a list that could be theirs isn't opened then, and the step says why ({ms} ms, {person.clicks} clicks)", not ok and "the person is busy in this browser" in out and not did, (did, out[:600]))
        says("they were in that window all the while", person.stayed(), person.away)
        person.on = False; person.thread.join(); ok, out, ms, _ = choose("Build", "Build 42"); says(f"and it works once they stop ({ms} ms)", ok and w.state["build"] == "42", (w.state["build"], out[:600]))
finally: w.close()
mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
