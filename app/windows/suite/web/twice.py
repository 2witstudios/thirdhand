"""Trial: whether the browser's own field and one of the page's ever say at once that they have the cursor, for how long, and whom Windows names then. twice.py chrome|edge"""
from drawing import *
import clicks
POLL = r"""Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; $A = [Windows.Automation.AutomationElement]; $top = $A::FromHandle([IntPtr]TOP); $was = ''; $end = [DateTimeOffset]::UtcNow.AddSeconds(100)
$has = New-Object Windows.Automation.PropertyCondition $A::HasKeyboardFocusProperty, $true
function Of($e) { $c = $e.Current; "$($c.ControlType.ProgrammaticName -replace 'ControlType.') $($c.ClassName)" }
[Console]::WriteLine('ready')
while ([DateTimeOffset]::UtcNow -lt $end) { $at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
 try { $all = @($top.FindAll('Descendants', $has) | % { Of $_ }) -join ' + '; $now = "$all | Windows names " + (Of $A::FocusedElement) } catch { $now = 'untold' }
 if ($now -ne $was) { [Console]::WriteLine("$at $now"); $was = $now }; Start-Sleep -Milliseconds 5 }"""
test = Page(sys.argv[1], "tiny"); test.c = mcp.start(full=True)
PAGE = "data:text/html,<title>Twice</title><input aria-label=Mine autofocus>"
try:
    until(lambda: "Number" in test.c.look(test.app)[1], 10, .1); clicks.bring(test.w.pid); time.sleep(4); seen = test.c.look(test.app)[1]; print(seen[:1500], flush=True)
    inside = seen[seen.find('page "'):]; own = re.search(r'\[(e\d+)\] (?:textfield|textarea|button|checkbox)[^\n]*', inside); print("the page's:", own and own[0], flush=True)
    w = subprocess.Popen(["pwsh", "-NoProfile", "-Command", POLL.replace("TOP", str(test.h))], stdout=subprocess.PIPE, text=True); w.stdout.readline(); rows = []; threading.Thread(target=lambda: rows.extend(l.strip() for l in w.stdout), daemon=True).start()
    for n in range(12):
        for what in (("click", "Address and search bar"), ("click", own[1])): at = time.time() * 1000; ok, out, ms = test.c.act(test.app, what); print(f"{at:.0f} {what}: {ms} ms, {out[:120]!r}", flush=True); time.sleep(.4 if n % 2 else 0)
    # The person's own ways there and back.
    for n in range(4):
        for k in ((0x11, 0x4C), (0x1B,), (0x1B,), (0x75,)):
            [u.keybd_event(x, 0, 0, 0) for x in k]; [u.keybd_event(x, 0, 2, 0) for x in reversed(k)]; print(f"{time.time() * 1000:.0f} keys {k}", flush=True); time.sleep(.6)
    time.sleep(1); w.kill(); print("\n".join(rows[:300]), flush=True)
    two = [r for r in rows if "OmniboxViewViews" in r.split(" | ")[0] and " + " in r.split(" | ")[0]]; print(f"SUM {sys.argv[1]}: {len(rows)} changes, {len(two)} of them with the browser's own field and another at once", flush=True)
finally: mcp.stop(); test.w.close()
