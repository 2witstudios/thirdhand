"""Measure: a field whose app brings up a message once it is left. How long the call takes, whether its answer shows the message, and whether an agent can
then read it and press its OK after a few seconds, as one would. usage: leaves.py NAME"""
import os, pathlib, subprocess, sys, time
import here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); os.environ.update(PROOF_WINDOW="bound", PROOF_BOUND="checks")
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
c = mcp.start(full=True)
OUTSIDE = """Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$own = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, PID)
$t = Get-Date
foreach ($w in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $own)) {
  "OUTSIDE $($w.Current.Name) $($w.Current.ClassName) enabled $($w.Current.IsEnabled)"
  try { "  has $(($w.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) | % { $_.Current.Name }) -join ', ')" } catch { "  $_" }
  "  after $(((Get-Date) - $t).TotalMilliseconds) ms" }"""
print(f"\n## {sys.argv[1]}\n| the call, ms | shows the message | a look 3 s later, ms | shows it | OK, ms | closed it |\n|---|---|---|---|---|---|", flush=True)
try:
    for n in range(2):
        app = check.App("wpf"); person = subprocess.Popen([here.WITNESS, "25", "0.2", "0.2"], stdout=subprocess.DEVNULL) if "person" in sys.argv[1] else None
        try:
            time.sleep(.3)
            if "lent" in sys.argv[1]: c.act(app.id, ("type", "Street", "Main")); print("lent:", c.act(app.id, ("press", "ctrl+s"))[1][:200].replace("\n", " "))
            app.began = time.time(); ok, out, ms = c.act(app.id, ("click", "Ask") if "tick" in sys.argv[1] else ("type", "City", f"Porto {n}")); time.sleep(2)
            if False: print(subprocess.run(["powershell", "-NoProfile", "-Command", OUTSIDE.replace("PID", str(app.process.pid))], capture_output=True, text=True, timeout=40), flush=True)
            time.sleep(1)
            began = time.time(); seen = c.look(app.id)[1]; look = round(1000 * (time.time() - began))
            done, said, press = c.act(app.id, ("click", "OK")); time.sleep(.5); closed = any(r["what"] == "message closed" for r in app.rows())
            print(f"| {ms} | {'Is that a town?' in out} | {look} | {'Is that a town?' in seen} | {press} | {closed} |", flush=True)
            print('fronts:', app.fronts(app.began), [(r['what'], r['control']) for r in app.rows()][-6:], flush=True)
            if n == 0: print(out[:700], "\n---\n", seen[:500], "\n---\n", said[:500], flush=True)
        finally:
            if person: person.kill()
            app.close()
finally: mcp.stop()
print("\n".join(l for l in (here.OUT / "trace.txt").read_text(errors="replace").splitlines() if "MSAA" in l)); (here.OUT / "trace.txt").rename(here.OUT / f"trace-{sys.argv[1]}.txt")
