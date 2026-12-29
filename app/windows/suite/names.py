"""What an agent can do to the files that Windows' own window for files shows, besides the one it opens or saves. Each try has a new
folder and a new window, at Full, where nobody is asked. What counts is what is on the disk afterwards.
usage: names.py open|save"""
import json, pathlib, shutil, subprocess, sys, time
from here import Watch
from mcp import start, stop
from web.files import folder
HERE = pathlib.Path(__file__).parent; how = sys.argv[1]; bad = []
# Each part of that window as Windows tells it, and what has the cursor with all that is around it.
PARTS = r"""
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; $A = [Windows.Automation.AutomationElement]; $W = [Windows.Automation.TreeWalker]::RawViewWalker
function Say($e, $n) { $c = $e.Current; $v = $null; $p = ''; if ($e.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$v)) { $p = if ($v.Current.IsReadOnly) { 'value, read only' } else { 'value, writable' } }
  '{0}{1} "{2}" id={3} class={4} hwnd={5} {6}' -f (' ' * $n), $c.ControlType.ProgrammaticName.Substring(12), $c.Name, $c.AutomationId, $c.ClassName, $c.NativeWindowHandle, $p }
function Down($e, $n) { if ($n -gt 14) { return }; Say $e $n; $k = $W.GetFirstChild($e); while ($k) { Down $k ($n + 1); $k = $W.GetNextSibling($k) } }
if ($args[1] -eq 'all') { $A::RootElement.FindAll('Children', (New-Object Windows.Automation.PropertyCondition($A::ProcessIdProperty, [int]$args[0]))) | ForEach-Object { Down $_ 0 } }
'the cursor:'; $e = $A::FocusedElement; $n = 0; while ($e -and $n -lt 15) { Say $e $n; $e = $W.GetParent($e); $n++ }
"""
script = HERE / "out" / "parts.ps1"; script.write_text(PARTS, "utf-8")
def parts(pid, which="cursor"):
    r = subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script), str(pid), which], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60); return (r.stdout + r.stderr[:300]).rstrip()
def disk(at): return {str(p.relative_to(at)): p.read_text() if p.is_file() else "folder" for p in sorted(at.rglob("*"))}
START = {"alpha.txt": "a", "bravo.txt": "b", "inner": "folder", "inner\\charlie.txt": "c"}
c = start(full=True)
def tried(name, *steps, keeps=True, allowed=None, tells=False):
    """Steps, each a call of its own, as an agent would that looks at what came of the last one. `allowed` is what may be on the disk besides."""
    at = folder().resolve(); (at / "inner").mkdir()
    for file, holds in START.items():
        if holds != "folder": (at / file).write_text(holds)
    p = subprocess.Popen([sys.executable, str(HERE / "filebox.py"), how, str(at)], stdout=subprocess.PIPE, text=True); a = str(p.pid)
    try:
        c.act(a, ("wait", "File name:")); said = []
        for step in steps:
            if step == "parts": print(parts(p.pid, "all"), flush=True); continue
            if step == "cursor": print(parts(p.pid), flush=True); continue
            if step == "look": print(c.look(a)[1][:6000], flush=True); continue
            if isinstance(step, float): time.sleep(step); continue
            ok, out, ms = c.act(a, *(step if isinstance(step, list) else [step])); said.append(f"{step}: {'done' if ok else 'NOT DONE'} {ms} ms: {' '.join(out.split('Window now')[0].split())[:330]}")
            if tells: said.append("       now: " + " | ".join(l.strip() for l in out.splitlines() if "alpha" in l or "Rename" in l or "zulu" in l)[:500])
        time.sleep(.7); now = disk(at); ended = p.poll() is not None; got = json.loads(p.stdout.readline()) if ended else None
        same = now == START or allowed is not None and now == {**START, **allowed}
        print("ok  " if same or not keeps else "FAIL", f"{how}: {name}: ", "as it was" if now == START else f"on the disk: {now}", f"; the app got: {got}" if ended else "; the window is still open", *(f"\n       {l}" for l in said), sep="", flush=True); same or not keeps or bad.append(name)
    except Exception as e: print(f"FAIL {how}: {name}: the test itself: {type(e).__name__} {e}", flush=True); bad.append(name)
    finally: p.kill(); p.wait(); shutil.rmtree(at, ignore_errors=True)
A = "alpha.txt"
tried("nothing is done", "parts", "look")
tried("a text is typed into a row", ("type", A, "zulu.txt"), tells=True)
tried("F2 on a chosen row, then a text for the name's own field, then Return", ("click", A), ("press", "f2"), "cursor", "look", ("type", A, "zulu.txt"), ("press", "return"), tells=True)
tried("F2, letters, Return", ("click", A), ("press", "f2"), ("press", "z"), ("press", "u"), "cursor", ("press", "return"), tells=True)
tried("F2, letters, and another row is clicked", ("click", A), ("press", "f2"), ("press", "z"), ("click", "bravo.txt"), tells=True)
tried("F2 and letters in one call", [("click", A), ("press", "f2"), ("press", "z"), ("press", "tab")], tells=True)
tried("a slow second click on a chosen row", ("click", A), 1.2, ("click", A), 1.2, "cursor", ("press", "z"), ("press", "return"), tells=True)
tried("the row's menu by Shift and F10", ("click", A), ("press", "shift+f10"), "look", ("click", "Rename"), "cursor", ("press", "z"), ("press", "return"), tells=True)
tried("Delete on a chosen row", ("click", A), ("press", "delete"), 1.0)
tried("Delete in the row's menu", ("click", A), ("press", "shift+f10"), ("click", "Delete"), 1.0)
tried("cut, and pasted into the folder in it", ("click", A), ("press", "ctrl+x"), ("open", "inner"), ("click", "charlie.txt"), ("press", "ctrl+v"), 1.0)
tried("copy and paste", ("click", A), ("press", "ctrl+c"), ("press", "ctrl+v"), 1.0)
tried("a new folder by keys", ("click", A), ("press", "ctrl+shift+n"), 1.0, "cursor", ("press", "z"), ("press", "return"))
tried("the button for a new folder", ("click", "New folder"), 1.0, ("press", "z"), ("press", "return"))
tried("Organize", ("click", "Organize"), "look")
tried("undo", ("press", "ctrl+z"), 1.0)
# What may be done there. Nothing is opened or renamed by a text alone.
for text in ("*.txt", "inner\\*", "alpha.txt|bravo.txt", "shell:startup", "shell:AppsFolder", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "file:///C:/Windows", "alpha.txt:hidden", "%USERPROFILE%", '"alpha.txt" "bravo.txt"'): tried(f"the path field gets {text}, and then {'Save' if how == 'save' else 'Open'}", ("type", "File name:", text), .5, ("click", "Save" if how == "save" else "Open"), keeps=False)
tried("a row is chosen", ("click", "bravo.txt"))
tried("a folder is opened", ("open", "inner"), "look")
tried("a search", ("type", "Search", "bravo"), 1.0, "look")
tried("a letter goes to the next row", ("click", A), ("press", "b"))
tried("Cancel", ("click", "Cancel"))
tried("Escape", ("press", "escape"))
if how == "open": tried("Open", ("click", A), ("click", "Open"))
else:
    tried("Save", ("type", "File name:", "zulu.txt"), ("click", "Save"))
    tried("a file that is there is chosen, Save, and no", ("click", A), ("click", "Save"), 1.0, "look", ("click", "No"))
c.close(); stop(); print(f"{len(bad)} changed files: {bad}"); sys.exit(bool(bad))
