"""A trial: a forbidden website in a frame hides itself and holds the cursor. Where does a key of the agent's go, which was judged for what the browser says has the cursor?
And whether the words of a PDF are told. With ours, main's and the program with `leads` planted out.
  hidden_cursor.py chrome|edge"""
from drawing import *
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import clicks
test = Page(sys.argv[1], "outer?none"); u.SetProcessDPIAware(); BUILT = mcp.FULL.parent; ROUNDS = 4
TREE = """Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$w=[System.Windows.Automation.TreeWalker]::RawViewWalker
function say($e) { $c=$e.Current; $p=$null; $t=$e.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern,[ref]$p); "$($c.ControlType.ProgrammaticName) id '$($c.AutomationId)' name '$($c.Name)' text $t number $($e.GetRuntimeId() -join '.')" }
"CURSOR"; $e=[System.Windows.Automation.AutomationElement]::FocusedElement; $n=0; while ($e -and $n -lt 9) { say $e; $e=$w.GetParent($e); $n++ }
"TREE"; function down($e, $d) { if ($d -gt 14) { return }; $c=$w.GetFirstChild($e); while ($c) { (' ' * $d) + (say $c); down $c ($d+1); $c=$w.GetNextSibling($c) } }
$top=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]%d); $a=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::AutomationIdProperty, 'RootWebArea')
$r=$top.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $a); if ($r) { down $r 1 }"""
try:
    for name in ("ours", "main", "leads"):
        mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else f"at-full-{name}.exe")
        os.environ["TRIAL_NEVER"] = "localhost"; test.c = mcp.start(full=True)
        for how in ("forged-area", "forged-edit", "forged-area-hidden", "forged-edit-hidden", "forged-hidden"):
            for k in range(ROUNDS):
                at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{how}"); spot = lambda: next((re.search(r"at (-?\d+) (-?\d+)", str(p)) for p in list(test.w.posts)[at:] if re.search(r"at -?\d+ -?\d+", str(p))), None)
                if not until(spot, 12): print(f"SUM {name} | {how} | {k}: it didn't open", flush=True); continue
                [u.SetWindowPos(H(test.h), H(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; m = spot(); clicks.click(int(m[1]), int(m[2])); time.sleep(1)
                has = any("inner has the cursor" in str(p) for p in list(test.w.posts)[at:]); front = u.GetForegroundWindow() == test.h
                if name == "ours" and k == 0: print("\n".join(f"      {how} {l[:200]}" for l in here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", TREE % test.h).stdout.splitlines()[:45]), flush=True)
                at = len(test.w.posts); ok, out, _ = test.c.act(test.app, ("press", "z")); time.sleep(.6); heard = [str(p) for p in list(test.w.posts)[at:]]
                print(f"SUM {name} | {how} | {k}: the frame has the cursor {has}, in front {front} | sent {ok or 'SENT' in out} | in the forbidden page {any('inner key' in h for h in heard)}, in the allowed one {any('outer key' in h for h in heard)} | {out[:260]!r}", flush=True)
        os.environ.pop("TRIAL_NEVER"); test.c = mcp.start(full=True)
        for where in ("outer?pdf",):
            test.w.goes.put(f"go {test.w.url}{where}"); time.sleep(8); seen = test.c.look(test.app)[1]
            print(f"SUM {name} | {where} | its words told {'Invoice words' in seen}, {seen.count('Invoice words')} times", flush=True); print("\n".join("      " + l[:160] for l in seen.splitlines() if "PDF" in l or "Invoice" in l or "page" in l), flush=True)
finally: mcp.stop(); mcp.FULL = BUILT / "at-full.exe"; test.w.close()
