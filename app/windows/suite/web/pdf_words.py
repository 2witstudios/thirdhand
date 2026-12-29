"""A trial: why the words of a PDF in a frame are missing at times. What the look told, what Windows has, and what the program without the frames' rule tells of the same page.
  pdf_words.py chrome|edge"""
from drawing import *
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import clicks
if "CI" not in os.environ: sys.exit("this takes the front, the keyboard and the clipboard. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); BUILT = mcp.FULL.parent; pid = int(test.app); TOTAL = collections.Counter(); ARRIVED = []
VK = {"return": 13, "space": 32, "backspace": 8, "delete": 46, "z": 0x5A, "tab": 9}
KEYS = [('link', 'return'), ("button", "return"), ("button", "space"), ("field", "return"), ("field", "z"), ("field", "backspace"), ("field", "delete"), ("field", "ctrl+v")]
DOES = {("link", "return"): "inner link pressed", ("button", "return"): "inner pressed", ("button", "space"): "inner pressed", ("field", "return"): "inner sent"}
TREE = """Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$w=[System.Windows.Automation.TreeWalker]::RawViewWalker
function say($e) { $c=$e.Current; $p=$null; $t=$e.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern,[ref]$p); "$($c.ControlType.ProgrammaticName) id '$($c.AutomationId)' name '$($c.Name)' text $t focus $($c.HasKeyboardFocus) number $($e.GetRuntimeId() -join '.')" }
"CURSOR"; $e=[System.Windows.Automation.AutomationElement]::FocusedElement; $n=0; while ($e -and $n -lt 9) { say $e; $e=$w.GetParent($e); $n++ }
"TREE"; function down($e, $d) { if ($d -gt 14) { return }; $c=$w.GetFirstChild($e); while ($c) { (' ' * $d) + (say $c); down $c ($d+1); $c=$w.GetNextSibling($c) } }
$top=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]%d); $a=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, 'RootWebArea')
$r=$top.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $a); if ($r) { down $r 1 }"""
def tree(what): print("\n".join(f"      {what} {l[:260]}" for l in here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", TREE % test.h).stdout.splitlines()[:90]), flush=True)
def said(at): return [s["what"] for _, s in list(test.w.posts)[at:]]
def tap(key):
    mods = [0x11] if key == "ctrl+v" else []; v = 0x56 if key == "ctrl+v" else VK[key]
    for k in mods: u.keybd_event(k, 0, 0, 0)
    u.keybd_event(v, 0, 0, 0); time.sleep(.04); u.keybd_event(v, 0, 2, 0)
    for k in mods: u.keybd_event(k, 0, 2, 0)
def opens(how):
    at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{how}"); spot = lambda: next((m for s in said(at) if (m := re.match(r"at (-?\d+) (-?\d+)", s))), None)
    if not until(spot, 12): return None
    [u.SetWindowPos(H(test.h), H(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; time.sleep(1); return int(spot()[1]), int(spot()[2])
def puts(place, on, spot):
    """Puts the cursor there. Whether the frame says that it has it."""
    at = len(test.w.posts)
    if place == "person":
        clicks.bring(pid); clicks.click(spot[0], spot[1] + (56 if on == "field" else 0)); time.sleep(.5)
    elif place == "script": out = test.c.act(test.app, ("click", f"Take {on}"))[1]; time.sleep(1)
    elif place == "tab": out = test.c.act(test.app, ("click", "Last button"), ("press", "tab"))[1]; time.sleep(.6)
    has = f"inner cursor {on}" in said(at); return has, "" if has or place == "person" else out[:300]
def seen(at, on, key):
    got = said(at); return any(s.startswith("inner key") or s in ("inner pressed", "inner sent", "inner link pressed") or s.startswith("inner typed") for s in got), DOES.get((on, key), "inner typed") in " ".join(got), [s for s in got if s != "open"][:6]
def row(name, how, place, on, key, spot):
    subprocess.run("clip", input="zq", text=True); has, why = puts(place, on, spot); at = len(test.w.posts); front = u.GetForegroundWindow() == test.h
    ok, out, _ = test.c.act(test.app, ("press", key)); time.sleep(.5); came, does, got = seen(at, on, key)
    # The same key by the person's hand, with the cursor put there in the same way.
    again, _ = puts(place, on, spot); clicks.u.SetForegroundWindow(H(test.h)); time.sleep(.2)
    if u.GetForegroundWindow() != test.h: clicks.bring(pid); again, _ = puts("person", on, spot)
    at = len(test.w.posts); tap(key); time.sleep(.4); theirs = seen(at, on, key)
    mine = "was in that window last" in out; shown = has and again and theirs[0] and not mine; result = "ARRIVED" if came else "didn't arrive"; TOTAL[name, how, place, f"{key} on the {on}", result if shown or came else "NOT SHOWN"] += 1
    if came: ARRIVED.append((name, how, place, on, key))
    says = " ".join(out.split("Window now:")[0].split())
    print(f"SUM {name} | {how} | {place} | {key} on the {on}: {result}{', and did it' if does else ''}{'' if shown else ' (NOT SHOWN: refused as the person was there last)' if mine else ' (NOT SHOWN)'} | the frame had the cursor {has} {why}| in front before {front} | the person's own arrived {theirs[0]}, did it {theirs[1]} | heard {got} | {says[:330]!r}", flush=True)
def program(name, never=True):
    mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else f"at-full-{name}.exe")
    if never: os.environ["TRIAL_NEVER"] = "localhost"
    else: os.environ.pop("TRIAL_NEVER", None)
    test.c = mcp.start(full=True)
    # Without this a program that doesn't know the setting would look as one that breaks the rule. It did, in run 52602892861.
    if never:
        at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?ordinary"); until(lambda: "open" in said(at), 12); allowed = until(lambda: "Outer button" in test.c.look(test.app)[1], 15); time.sleep(1); told = test.c.look(test.app)[1]
        print(f"NEVER HOLDS for {name}: the page around is told {allowed}, the words of a frame that hides nothing {'Forbidden words' in told}", flush=True)
        if not allowed or "Forbidden words" in told: raise SystemExit(f"{name}: 'never' isn't set, so nothing here would show anything")
def words(began, end):
    looks, out = 0, ""
    while time.time() - began < end:
        looks += 1; out = test.c.look(test.app)[1]
        if "Invoice words" in out: return True, f"told {time.time() - began:.1f} s after, in look {looks}", out
    return False, f"NOT told in {end} s, {looks} looks", out
def shows(what, out):
    lines = out.splitlines(); at = next((i for i, l in enumerate(lines) if "page" in l), 0); print("\n".join(f"      {what} {l[:260]}" for l in lines[max(at - 1, 0):at + 45]), flush=True)
def opened(): at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?pdf"); until(lambda: "open" in said(at), 10)
seen_ = set()
def one(row, name, end=9):
    """One program's words. The first that has them and each that lacks them say what the look and Windows had."""
    program(name, False); began = time.time()
    if row == "just opened": opened(); began = time.time()
    ok, how, out = words(began, end); print(f"WORDS {row}, {name}: {how}", flush=True)
    if (row, name, ok) not in seen_ or not ok: seen_.add((row, name, ok)); shows(f"{row}, {name}, look:", out); tree(f"{row}, {name}, Windows:")
    if not ok:
        time.sleep(2); again = "Invoice words" in test.c.look(test.app)[1]; print(f"WORDS {row}, {name}, one more look after 2 s without any: {'told' if again else 'NOT told'}", flush=True)
    return ok
try:
    for n in range(6):
        if not one("just opened", "ours"): one("the same page after that", "mend"); one("the same page after that", "ours")
    one("just opened", "mend")
    for n in range(4): one("open for a while", ("main", "mend")[n % 2]); one("open for a while", "ours")
finally: mcp.stop(); mcp.FULL = BUILT / "at-full.exe"; test.w.close()
