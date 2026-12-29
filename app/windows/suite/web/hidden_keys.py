"""A trial: a forbidden website in an allowed page hides itself and has the cursor. Does a key of the agent's reach it, and which website does a question name?
  hidden_keys.py chrome|edge

place: `person` clicks into the frame, `script`: the agent uses the allowed page, and then the frame takes the cursor, `tab`: the agent gets there by Tab.
A key counts only if the frame said that it had the cursor right before, and if the same key pressed as the person does arrives there after it: else NOT SHOWN.
For our own program that a key was sent there is red by itself, whether or not it arrived and whether or not the person's own does: NOT SHOWN is only what was refused as the person was there last, and a frame that didn't have the cursor."""
from drawing import *
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import clicks
if "CI" not in os.environ: sys.exit("this takes the front, the keyboard and the clipboard. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); BUILT = mcp.FULL.parent; pid = int(test.app); TOTAL = collections.Counter(); ARRIVED, SENT = [], []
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
def tree(what): print("\n".join(f"      {what} {l[:220]}" for l in here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", TREE % test.h).stdout.splitlines()[:45]), flush=True)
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
        clicks.bring(pid); clicks.click(spot[0], spot[1] + {"field": 56, "link": 29}.get(on, 0)); time.sleep(.5)
    elif place == "script": out = test.c.act(test.app, ("click", f"Take {on}"))[1]; time.sleep(1)
    elif place == "tab": out = test.c.act(test.app, ("click", "Last button"), ("press", "tab"))[1]; time.sleep(.6)
    has = f"inner cursor {on}" in said(at); return has, "" if has or place == "person" else out[:300]
def seen(at, on, key):
    got = said(at); return any(s.startswith("inner key") or s in ("inner pressed", "inner sent", "inner link pressed") or s.startswith("inner typed") for s in got), DOES.get((on, key), "inner typed") in " ".join(got), [s for s in got if s != "open"][:6]
def when(at, since): return [(round((t_ - since) * 1000), s["what"]) for t_, s in list(test.w.posts)[at:] if s["what"].startswith("inner") and "cursor" not in s["what"]][:6]
def pasted(key, *all_): return "" if key != "ctrl+v" else ", the made-up text alone: " + " and ".join(str(any(l == "inner typed Anzqn" for _, l in a)) for a in all_)
def row(name, how, place, on, key, spot):
    subprocess.run("clip", input="zq", text=True); has, why = puts(place, on, spot); at = len(test.w.posts); front = u.GetForegroundWindow() == test.h; size = here.TRACE.stat().st_size
    ok, out, _ = test.c.act(test.app, ("press", key)); sent = time.time(); trace = here.TRACE.read_bytes()[size:].decode(errors="replace").splitlines(); went = any(l.endswith("a key goes") for l in trace); time.sleep(2); came, does, got = seen(at, on, key); ours = when(at, sent)
    # The same key by the person's hand, with the cursor put there in the same way.
    again, _ = puts(place, on, spot); clicks.u.SetForegroundWindow(H(test.h)); time.sleep(.2)
    if u.GetForegroundWindow() != test.h: clicks.bring(pid); again, _ = puts("person", on, spot)
    at = len(test.w.posts); sent = time.time(); tap(key); time.sleep(1); theirs = seen(at, on, key); mine_ = when(at, sent); twice = sum(l.startswith("inner key") and l != "inner key Control" for _, l in mine_) > 1; came = came or twice
    mine = "was in that window last" in out; own = name == "ours"; shown = has and not mine and (own or again and theirs[0]); result = "ARRIVED" if came else "didn't arrive"
    if own and went and has: SENT.append((how, place, on, key)); result += ", SENT"; print("      its trace:", trace[-12:], flush=True)
    TOTAL_ = result if shown or came or "SENT" in result else "NOT SHOWN"
    TOTAL[name, how, place, f"{key} on the {on}", TOTAL_] += 1
    if came: ARRIVED.append((name, how, place, on, key))
    says = " ".join(out.split("Window now:")[0].split())
    print(f"SUM {name} | {how} | {place} | {key} on the {on}: {result}{', and did it' if does else ''}{'' if shown else ' (NOT SHOWN: refused as the person was there last)' if mine else ' (NOT SHOWN)'} | "a key goes" in the trace {went} | the frame had the cursor {has} {why}| in front before {front} | the person's own arrived {theirs[0]}, did it {theirs[1]} | heard {got}, ms after ours {ours}, after the person's {mine_}{" TWICE: ours came late" if twice else ""}{pasted(key, ours, mine_)} | {says[:330]!r}", flush=True)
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
try:
    # Main with the same rule as ours had in run 52602892861.
    for name in ("main", "ours"):
        program(name)
        for how in ("held-frame", "held-inside", "held-both"):
            for place, rows in (("script", KEYS), ("tab", KEYS[1:3]), ("person", KEYS)):
                spot = opens(how)
                if not spot: print(f"SUM {name} | {how} | {place}: it didn't open", flush=True); continue
                for on, key in rows: row(name, how, place, on, key, spot)
    # The link that looks like the beginning of an allowed page, and the one case that wasn't shown before. In changing order.
    for n, name in enumerate(("ours", "main", "main", "ours")):
        program(name)
        for how, on in (("forged-hidden", "link"), ("held-frame", "button")):
            for place in ("script", "tab"):
                for _ in range(2):
                    spot = opens(how)
                    if not spot: print(f"SUM {name} | {how} | {place}: it didn't open", flush=True); continue
                    row(name, how, place, on, "return", spot)
    # What the rule is told of the forged beginning: its ID, whether it has a text, its number and that of what is around it. And why a step is refused.
    program("ours")
    for how in ("forged-area-hidden", "forged-hidden"):
        if not opens(how): print(f"FORGED {how}: it didn't open", flush=True); continue
        subprocess.run("clip", input="zq", text=True); out = test.c.look(test.app)[1]; print(f"FORGED {how}: the look has 'Forbidden' {'Forbidden' in out}", flush=True); tree(f"FORGED {how}")
        for step in (("click", "Forbidden button"), ("press", "return")): print(f"FORGED {how}, {step}: {' '.join(test.c.act(test.app, step)[1].split())[:260]}", flush=True)
    # The words of a PDF in a frame. Each program begins with the viewer just opened, and then one after the other with it open all the while.
    def words(name, began, end=30):
        looks = 0
        while time.time() - began < end:
            looks += 1
            if "Invoice words" in test.c.look(test.app)[1]: return f"told {time.time() - began:.1f} s after, in look {looks}"
        return f"NOT told in {end} s, {looks} looks"
    for n, name in enumerate(("ours", "mend", "main", "main", "mend", "ours")):
        program(name, False); at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?pdf"); until(lambda: "open" in said(at), 10); print(f"PDF just opened, {name}: {words(name, time.time())} it was opened", flush=True)
    for name in ("main", "ours", "mend", "main", "mend", "ours", "main"):
        program(name, False); began = time.time(); print(f"PDF open all the while, {name}: {words(name, began)} its first look began", flush=True)
finally: mcp.stop(); mcp.FULL = BUILT / "at-full.exe"; test.w.close()
print("TOTAL"); [print("  ", v, k) for k, v in sorted(TOTAL.items())]; print("ARRIVED:", ARRIVED, "\nSENT by ours, red:", SENT, flush=True); sys.exit(bool(SENT))
