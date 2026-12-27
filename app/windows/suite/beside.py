"""Someone types in the app in front while an agent fills in a form behind it. Neither may get the other's text.
Opens a window that takes the front and the keyboard: only for a machine nobody is using, so it runs in CI or with --nobody-here."""
import ctypes, json, os, pathlib, subprocess, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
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
def bring(pid, click):
    """As the person does it: a click where the app shows nothing."""
    h = None
    while h := u.FindWindowExW(None, ctypes.c_void_p(h), "Chrome_WidgetWin_1", None):
        p, r = ctypes.c_ulong(), (ctypes.c_long * 4)(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)); u.GetWindowRect(ctypes.c_void_p(h), r)
        if p.value == pid and u.IsWindowVisible(ctypes.c_void_p(h)): u.SetWindowPos(ctypes.c_void_p(h), None, 0, 0, 0, 0, 0x13); time.sleep(.1); return click(r[2] - 40, r[3] - 40)
def beside(how, work):
    """The witness types (gap, pause, lead, seconds) while `work` goes on; gives (right, said, ms, out)."""
    gap, pause, lead, seconds = how
    w = subprocess.Popen([here.WITNESS, *map(str, (seconds, gap, pause))], stdout=subprocess.PIPE, text=True); w.stdout.readline(); since, had = time.time(), front()
    with here.Watch() as watch:
        time.sleep(lead); began = time.time(); ok, out, ms = work(); worked = [round((t - since) * 1000) for t in (began, time.time())]
        said = json.loads(w.stdout.readline()); said |= {"front": had, "came": here.came_up(watch.moves, since), "worked": worked}
    w.wait(); return ok, said, ms, out
def fair(how, work):
    """A try in which another program had the front before the work began says nothing about it: once more, twice at most."""
    for left in (2, 1, 0):
        got = beside(how, work)
        if got[1]["typed"] or got[1]["front"] == "Witness" or not left: return got
        print("       again:", got[1]["front"], "was in front before it began, and nobody typed", flush=True)
def check(name, runs, work, *how, keys):
    if "ONLY_LAST" in os.environ: return
    got = [fair(how, work) for _ in range(runs)]; typed = [g[1] for g in got]; here.astray(name, typed)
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
T = pathlib.Path("C:/Users/Public/trace.txt"); T.exists() and T.unlink()
from web import Web
w = Web(); a = str(w.pid); n = 0
def page():
    global n; n += 1; want = {"version": f"1.{n}", "notes": f"Faster.\nFixes {n}.", "description": f"Run {n}.\nÜber alles", "category": ("Utilities", "Developer Tools")[n % 2], "build": ("41", "43")[n % 2]}
    ok, out, ms = c.act(a, ("type", "Version", want["version"]), ("type", "What's new", want["notes"]), ("type", "Description", want["description"]), ("choose", "Category", want["category"]), ("choose", "Build", want["build"]), ("click", "Save draft")); time.sleep(.5)
    held = {k: (w.state["saved"] or {}).get(k) for k in want}; return ok and held == want, f"{held} {out}", ms
try:
    c.look(a); check("typing while a page is filled in", 5, page, .08, .4, 0, 7, keys=True)
    check("the same without a pause", 5, page, .04, .04, 0, 5, keys=True)
    from clicks import click
    def just_in_front(n):
        """Chrome was in front, and a console took the front with nobody touching anything. Windows would let Chrome come forward again."""
        c.act(a, {"do": "front"}, ("wait", "Version")) if n % 2 else bring(w.pid, click); time.sleep(.3)
        k = subprocess.Popen(["cmd.exe", "/c", "ping -n 20 127.0.0.1 >nul"], creationflags=0x10); end = time.time() + 4
        while time.time() < end and "CASCADIA" not in (kind := front()) and "Console" not in kind: time.sleep(.005)
        if "CASCADIA" not in kind and "Console" not in kind: k.kill(); return None
        console = u.GetForegroundWindow()
        open(T, 'a').write(f'{time.time():.4f} ===== try {n}, console in front\n')
        with here.Watch() as watch: ok, out, ms = page(); time.sleep(.3)
        open(T, 'a').write(''.join(f'{at:.4f} IS {what[-40:]}\n' for at, what in watch.moves))
        u.PostMessageW(ctypes.c_void_p(console), 0x10, None, None); k.kill(); time.sleep(.5); return ok, [m for m in watch.moves if m[1].endswith(f" {w.pid}")], out[:300]
    tries = [t for t in map(just_in_front, range(10)) if t]; came = [t for t in tries if not t[0] or t[1]]; good = len(tries) > 5 and not came
    print("ok  " if good else "FAIL", f"nor does Chrome come forward again just after it was in front: {len(came)} of {len(tries)}", *([] if good else came[:3]), flush=True); good or bad.append("just in front")
finally:
    w.close()
    print(*sorted(T.read_text().splitlines())[:260], sep='\n', flush=True)
mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
