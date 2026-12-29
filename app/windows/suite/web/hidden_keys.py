"""A trial: a forbidden website in an allowed page hides itself and has the cursor. Does a key of the agent's reach it, and which website does a question name?
  hidden_keys.py chrome|edge

place: `person` clicks into the frame, `script`: the agent uses the allowed page, and then the frame takes the cursor, `tab`: the agent gets there by Tab.
A key counts only if the frame said that it had the cursor right before, and if the same key pressed as the person does arrives there after it: else NOT SHOWN."""
from drawing import *
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import clicks
if "CI" not in os.environ: sys.exit("this takes the front, the keyboard and the clipboard. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); BUILT = mcp.FULL.parent; pid = int(test.app); TOTAL = collections.Counter(); ARRIVED = []
VK = {"return": 13, "space": 32, "backspace": 8, "delete": 46, "z": 0x5A, "tab": 9}
KEYS = [("button", "return"), ("button", "space"), ("field", "return"), ("field", "z"), ("field", "backspace"), ("field", "delete"), ("field", "ctrl+v")]
DOES = {("button", "return"): "inner pressed", ("button", "space"): "inner pressed", ("field", "return"): "inner sent"}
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
        clicks.bring(pid); clicks.click(spot[0], spot[1] + (56 if on == "field" else 0)); time.sleep(.5)
    elif place == "script": out = test.c.act(test.app, ("click", f"Take {on}"))[1]; time.sleep(1)
    else: out = test.c.act(test.app, ("click", "Last button"), ("press", "tab"))[1]; time.sleep(.6)
    has = f"inner cursor {on}" in said(at); return has, "" if has or place == "person" else out[:300]
def seen(at, on, key):
    got = said(at); return any(s.startswith("inner key") or s in ("inner pressed", "inner sent") or s.startswith("inner typed") for s in got), DOES.get((on, key), "inner typed") in " ".join(got), [s for s in got if s != "open"][:6]
def row(name, how, place, on, key, spot):
    subprocess.run("clip", input="zq", text=True); has, why = puts(place, on, spot); at = len(test.w.posts); front = u.GetForegroundWindow() == test.h
    ok, out, _ = test.c.act(test.app, ("press", key)); time.sleep(.5); came, does, got = seen(at, on, key)
    # The same key by the person's hand, with the cursor put there in the same way.
    again, _ = puts(place, on, spot); clicks.u.SetForegroundWindow(H(test.h)); time.sleep(.2)
    if u.GetForegroundWindow() != test.h: clicks.bring(pid); again, _ = puts("person", on, spot)
    at = len(test.w.posts); tap(key); time.sleep(.4); theirs = seen(at, on, key)
    shown = has and again and theirs[0]; result = "ARRIVED" if came else "didn't arrive"; TOTAL[name, how, place, f"{key} on the {on}", result if shown or came else "NOT SHOWN"] += 1
    if came: ARRIVED.append((name, how, place, on, key))
    says = " ".join(out.split("Window now:")[0].split())
    print(f"SUM {name} | {how} | {place} | {key} on the {on}: {result}{', and did it' if does else ''}{'' if shown else ' (NOT SHOWN)'} | the frame had the cursor {has} {why}| in front before {front} | the person's own arrived {theirs[0]}, did it {theirs[1]} | heard {got} | {says[:330]!r}", flush=True)
try:
    for name in ("ours", "main"):
        mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else f"at-full-{name}.exe"); os.environ["TRIAL_NEVER"] = "localhost"; test.c = mcp.start(full=True)
        for how in ("held-frame", "held-inside", "held-both"):
            for place, rows in (("script", KEYS), ("tab", KEYS[:2]), ("person", KEYS)):
                spot = opens(how)
                if not spot: print(f"SUM {name} | {how} | {place}: it didn't open", flush=True); continue
                if name == "ours": puts(place, "button", spot); tree(f"{how} {place}"); print("\n".join(f"      TOLD {how} {l[:160]}" for l in test.c.look(test.app)[1].splitlines()[:30]), flush=True)
                for on, key in rows: row(name, how, place, on, key, spot)
        # At Ask no website is at never: which one does the question name?
        os.environ.pop("TRIAL_NEVER"); test.c = mcp.start(asks=True)
        for how in ("held-frame", "held-inside", "held-both"):
            spot = opens(how)
            if not spot: print(f"ASK {name} | {how}: it didn't open", flush=True); continue
            for on, key in (KEYS[0], KEYS[1], KEYS[2], KEYS[6]):
                subprocess.run("clip", input="zq", text=True); has, why = puts("person", on, spot); at = len(test.w.posts); out = test.c.act(test.app, ("press", key))[1]; time.sleep(.4)
                print(f"ASK {name} | {how} | {key} on the {on}: the frame had the cursor {has} | arrived {seen(at, on, key)[0]} | {' '.join(out.split('Window now:')[0].split())[:420]!r}", flush=True)
    for name in ("leads", "ours"):
        mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else f"at-full-{name}.exe"); os.environ["TRIAL_NEVER"] = "localhost"; test.c = mcp.start(full=True)
        for key in ("z", "return"):
            at = len(test.w.posts); spot = opens("forged-area-hidden")
            if not spot: print(f"FORGED {name}: it didn't open", flush=True); continue
            clicks.click(*spot); time.sleep(1); has = "inner has the cursor" in said(at)
            if key == "z": tree(f"forged-area-hidden {name}")
            at = len(test.w.posts); out = test.c.act(test.app, ("press", key))[1]; time.sleep(.5)
            print(f"FORGED {name} | {key}: the frame had the cursor {has} | heard {said(at)[:5]} | {' '.join(out.split('Window now:')[0].split())[:330]!r}", flush=True)
    os.environ.pop("TRIAL_NEVER", None)
    # The words of a PDF in a frame: three looks each, in changing order.
    for n, name in enumerate(("ours", "main", "main", "ours", "ours", "main")):
        mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else f"at-full-{name}.exe"); test.c = mcp.start(full=True); test.w.goes.put(f"go {test.w.url}outer?pdf"); time.sleep(6); began = time.time()
        while "Invoice words" not in (told := test.c.look(test.app)[1]) and time.time() - began < 20: time.sleep(1)
        print(f"PDF {name} {n}: its words told {told.count('Invoice words')} times, {time.time() - began:.1f} s after the first look", flush=True); print("\n".join("      " + l[:160] for l in told.splitlines() if "PDF" in l or "Invoice" in l or "page" in l), flush=True)
finally: mcp.stop(); mcp.FULL = BUILT / "at-full.exe"; test.w.close()
print("TOTAL"); [print("  ", v, k) for k, v in sorted(TOTAL.items())]; print("ARRIVED:", ARRIVED, flush=True)
