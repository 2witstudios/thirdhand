"""Trial: a sign-in page to which keys were sent without a sign. For each key: what it was judged for, what has the cursor before and after by
Windows' own word, which field holds the letter afterwards, and whether the person was asked. Nothing is sent off. signin.py chrome|edge ask|full|quiet
`quiet`: nothing extra is asked before a key, only afterwards who holds the letters"""
import os, pathlib, re, subprocess, sys, tempfile, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
NAME, HOW = sys.argv[1:3]; EXE = {"chrome": "Google/Chrome/Application/chrome.exe", "edge": "Microsoft/Edge/Application/msedge.exe"}[NAME]
exe = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], EXE)).exists())
os.environ["THIRDHAND_TRACE"] = "1"
if HOW == "quiet": os.environ["TRIAL_QUIET"] = "1"
c = mcp.start(full=HOW != "ask", chat=HOW == "ask")
if HOW == "ask": c.caller = {"agent": "sign-in", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}]}; c.says = "yes"
def traced(): return here.TRACE.read_text("utf8", errors="replace").splitlines() if here.TRACE.exists() else []
# A password field's own text is never asked for, only its length as it is shown.
ASK = r"""Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [Windows.Automation.AutomationElement]; $V = [Windows.Automation.ValuePattern]::Pattern
function Say($e) { $c = $e.Current; $v = $null; $has = $e.TryGetCurrentPattern($V, [ref]$v)
 $holds = if (-not $has) { 'no value' } elseif ($c.IsPassword) { "password, $($v.Current.Value.Length) long" } else { "'$($v.Current.Value)'" }
 "$($c.ControlType.ProgrammaticName -replace 'ControlType.') name '$($c.Name)' id '$($c.AutomationId)' class '$($c.ClassName)' by $($c.FrameworkId) at $($c.BoundingRectangle) offscreen $($c.IsOffscreen): $holds" }
"FOCUS " + (Say $A::FocusedElement)
$is = New-Object Windows.Automation.OrCondition (New-Object Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([Windows.Automation.ControlType]::Edit)), (New-Object Windows.Automation.PropertyCondition $A::ControlTypeProperty, ([Windows.Automation.ControlType]::ComboBox))
$own = New-Object Windows.Automation.PropertyCondition $A::ProcessIdProperty, PID
foreach ($w in $A::RootElement.FindAll('Children', $own)) { "WINDOW '$($w.Current.Name)'"; foreach ($e in $w.FindAll('Descendants', $is)) { "FIELD " + (Say $e) } }"""
def tells(pid): return [l.strip()[:330] for l in subprocess.run(["pwsh", "-NoProfile", "-Command", ASK.replace("PID", str(pid))], capture_output=True, text=True, timeout=60).stdout.splitlines() if l.strip()]
URLS = ["https://en.wikipedia.org/w/index.php?title=Special:UserLogin"] * 6 + ["https://archive.org/", "https://developer.mozilla.org/en-US/"]
try:
    for n, url in enumerate(URLS):
        p = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp(prefix='proof-')}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url])
        try:
            time.sleep(7); clicks.bring(p.pid); time.sleep(3); seen = c.look(str(p.pid))[1]; inside = seen[seen.find('page "'):] if 'page "' in seen else ""
            print(f"\n##### {NAME} {HOW} round {n}: {url}", flush=True); print("\n".join(l[:150] for l in seen.splitlines()[:75]), flush=True)
            field = re.search(r'\[(e\d+)\] (?:textfield|searchfield|combobox|textarea|textbox)[^\n]*', inside)
            if not field: print("NO FIELD in its page", flush=True); continue
            print("TAKES", field[0][:150], flush=True); print("\n".join("  before: " + l for l in tells(p.pid)), flush=True)
            # As an agent does it, all in one call; each by itself; and with a second between.
            each = [("click", field[1]), ("press", "z"), ("press", "q"), ("press", "backspace")]; way = ["at once", "one by one", "a second between"][n % 3]; print("WAY", way, flush=True)
            for step in [each] if way == "at once" else [[s] for s in each]:
                was, asked = len(traced()), len(c.asked); ok, out, ms = c.act(str(p.pid), *step)
                if way == "a second between": time.sleep(1)
                print(f"STEP {step}: {out[:900]!r}\n  ASKED: {[a[0] for a in c.asked[asked:]]}", flush=True)
                print("\n".join("  trace: " + l[:260] for l in traced()[was:]), flush=True)
                print("\n".join("  after: " + l for l in tells(p.pid)), flush=True)
            here.picture(here.OUT / f"{NAME}-{HOW}-{n}.png")
        finally: p.terminate(); p.wait()
finally: mcp.stop()
