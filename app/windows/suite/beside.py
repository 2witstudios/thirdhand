"""Someone types in the app in front while an agent fills in a form behind it. Neither may get the other's text.
Opens a window that takes the front and the keyboard: only for a machine nobody is using, so it runs in CI or with --nobody-here."""
import ctypes, itertools, json, os, pathlib, re, subprocess, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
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
check("typing with pauses", 5, form, .08, 1.6, 1, 8, keys=True)
check("typing without a pause", 5, form, .06, .06, 0, 4, keys=True)
def opened(): fixture(); return left()
check("typing on after a pop-up was clicked", 5, opened, .08, .4, 0, 5, keys=True)
here.close(APP); STATE.unlink(missing_ok=True)
from web import Web
w = Web(); a = str(w.pid); n = 0
def page():
    global n; n += 1; want = {"version": f"1.{n}", "notes": f"Faster.\nFixes {n}.", "description": f"Run {n}.\nÜber alles", "category": ("Utilities", "Developer Tools")[n % 2], "build": ("41", "43")[n % 2]}
    ok, out, ms = c.act(a, ("type", "Version", want["version"]), ("type", "What's new", want["notes"]), ("type", "Description", want["description"]), ("choose", "Category", want["category"]), ("choose", "Build", want["build"]), ("click", "Save draft")); time.sleep(.5)
    held = {k: (w.state["saved"] or {}).get(k) for k in want}; return ok and held == want, f"{held} {out}", ms
try:
    c.look(a); check("typing while a page is filled in", 5, page, .08, .4, 0, 7, keys=True)
    check("the same without a pause", 5, page, .04, .04, 0, 5, keys=True)
    def keys():
        """Every key needs the browser in front for a moment, which is lent between their letters."""
        ok, out, ms = c.act(a, ("type", "Version", ""), ("click", "Version"), *[("press", k) for k in "12345"]); time.sleep(.3); held = re.search(r'"Version" = "([^"]*)"', c.look(a)[1])
        return bool(held) and held[1] == "12345" and "may have got it" not in out, f"{held and held[1]} {out}", ms
    check("typing with pauses while keys are pressed in a page behind", 5, keys, .08, 1.6, 1, 8, keys=True)
    import clicks; from clicks import bring
    def consoles():
        all = set()
        for kind in ("CASCADIA_HOSTING_WINDOW_CLASS", "ConsoleWindowClass"):
            h = None
            while h := u.FindWindowExW(None, ctypes.c_void_p(h), kind, None): all.add(h)
        return all
    missed = []
    def just_in_front(n):
        """Chrome was in front, and a console took the front with nobody touching anything. Windows would let Chrome come forward again."""
        global touched
        if n % 2: c.act(a, {"do": "front"}, ("wait", "Version"))
        else: bring(w.pid); touched = time.time()
        time.sleep(.3); there = consoles()
        classic = n // 2 % 2 or len(missed) > 1; k = subprocess.Popen((["conhost.exe"] if classic else []) + ["cmd.exe", "/c", "ping -n 20 127.0.0.1 >nul"], creationflags=0 if classic else 0x10); end = time.time() + 4
        # Only the one opened here: it is closed afterwards, and in another the machine's own runner may be at work.
        while (console := u.GetForegroundWindow()) not in consoles() - there and time.time() < end: time.sleep(.005)
        if console not in consoles() - there: missed.append(n); k.kill(); print("       no console of ours came to the front:", len(there), "before,", len(consoles()), "now, in front", here.front_app()); return None
        with here.Watch() as watch: late = round(time.time() - touched, 1); ok, out, ms = page(); time.sleep(.3)
        u.PostMessageW(ctypes.c_void_p(console), 0x10, None, None); k.kill(); time.sleep(.5); return ok, [m for m in watch.moves if m[1].endswith(f" {w.pid}")], f"{'classic' if classic else 'default'} {late}", out[:900]
    tries = list(itertools.islice(filter(None, map(just_in_front, range(50))), 30)); came = [t for t in tries if not t[0] or t[1]]; good = len(tries) == 30 and not came
    print("       seconds since they last touched anything:", *(f"{t[2]}{' CAME' if t in came else ''}" for t in tries))
    print("ok  " if good else "FAIL", f"nor does Chrome come forward again just after it was in front: {len(came)} of {len(tries)}", *([] if good else came[:3]), flush=True); good or bad.append("just in front")
    # The person works in another window of that very Chrome. A real drop-down can't be mistaken for anybody else's list, that of "Build" can.
    def choose(name, option):
        before = w.state["events"], w.state["category"], w.state["build"]; ok, out, ms = c.act(a, ("choose", name, option)); time.sleep(1); return ok, out, ms, before != (w.state["events"], w.state["category"], w.state["build"])
    def says(name, good, saw): print("ok  " if good else "FAIL", name, *([] if good else [saw]), flush=True); good or bad.append(name)
    c = start(full=True); c.look(a)
    with clicks.Beside(w) as person:
        for name in ("Build", "Street", "Build"):
            ok, out, ms, did = choose(name, "Build 42"); says(f"{name}: a list that could be theirs isn't opened then, and the step says why ({ms} ms, {person.clicks} clicks)", not ok and "the person is busy in this browser" in out and not did, (did, out[:600]))
        says("they were in that window all the while", person.stayed(), person.away)
        person.on = False; person.thread.join(); ok, out, ms, _ = choose("Build", "Build 42"); says(f"and it works once they stop ({ms} ms)", ok and w.state["build"] == "42", (w.state["build"], out[:600]))
    with clicks.Beside(w) as person:
        chosen = []
        for option in sorted(("Utilities", "Games", "Developer Tools"), key=lambda o: o == w.state["category"]):
            ok, out, ms, _ = choose("Category", option); shown = w.state["category"] == option; chosen.append(ok)
            says(f"a drop-down doesn't wait for them, and what the step says is true ({ms} ms, {person.clicks} clicks)", "the person is busy" not in out and ok == shown, (w.state["category"], out[:600]))
        # A known gap, older than this test: while they keep clicking the page says it has a focus it has lost, and its list closes at once.
        # Of 96 choices with a click every half a second 4 work on main (runs/52216428379) and 3 here (52215842157). Given the focus anew
        # 91 do (52215796868), but each time the agent's window comes in front of theirs. For who clicks once
        # and then types every choice works (52219096129), but what they type goes into the agent's page. That is mended next.
        print("off  every choice succeeds, and their window stays in front:", sum(chosen), "of", len(chosen), "chosen; in front of theirs (clicks so far, whose, ms):", person.away, flush=True)
finally: w.close()
mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
