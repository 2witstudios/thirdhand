"""What an agent can do to the files that Windows' own window for files shows, besides the one it opens or saves. Each try has a new
folder and a new window, at Full, where nobody is asked. What counts is what is on the disk afterwards.
usage: names.py open|save"""
import os, pathlib, re, shutil, subprocess, sys, time
from here import BUILT
from mcp import start, stop
from web.files import folder
HERE = pathlib.Path(__file__).parent; how = sys.argv[1]; bad = []
# Each part of that window as Windows tells it, and what has the cursor with all that is around it. Measuring only: `pip install comtypes`.
import comtypes, comtypes.client
comtypes.client.GetModule("UIAutomationCore.dll"); from comtypes.gen import UIAutomationClient as U
uia = comtypes.CoCreateInstance(comtypes.GUID("{ff48dba4-60ef-4201-aa87-54103eef594e}"), interface=U.IUIAutomation, clsctx=1); walk = uia.RawViewWalker
KINDS = {getattr(U, n): n[4:-13] for n in dir(U) if n.startswith("UIA_") and n.endswith("ControlTypeId")}
def says(e):
    def of(id, what): p = e.GetCurrentPattern(id); return p.QueryInterface(what) if p else None
    more = []; v, l = of(U.UIA_ValuePatternId, U.IUIAutomationValuePattern), of(U.UIA_LegacyIAccessiblePatternId, U.IUIAutomationLegacyIAccessiblePattern)
    if v: more.append("value, read only" if v.CurrentIsReadOnly else "value, writable")
    if of(U.UIA_InvokePatternId, U.IUIAutomationInvokePattern): more.append("Invoke")
    if l and l.CurrentDefaultAction: more.append(f"default action {l.CurrentDefaultAction!r}")
    if e.CurrentHasKeyboardFocus: more.append("HAS THE CURSOR")
    return f'{KINDS.get(e.CurrentControlType)} "{e.CurrentName}" id={e.CurrentAutomationId} class={e.CurrentClassName} hwnd={e.CurrentNativeWindowHandle or 0} {"; ".join(more)}'
def told(e, n):
    try: return " " * n + says(e)
    except comtypes.COMError as x: return " " * n + f"gone: {x.hresult}"
def parts(pid, which="cursor"):
    out = []
    def down(e, n):
        if n > 14 or len(out) > 260: return
        out.append(told(e, n)); k = walk.GetFirstChildElement(e)
        while k: down(k, n + 1); k = walk.GetNextSiblingElement(k)
    try:
        if which == "all":
            k = walk.GetFirstChildElement(uia.GetRootElement())
            while k:
                if k.CurrentProcessId == pid: down(k, 0)
                k = walk.GetNextSiblingElement(k)
        out.append("the cursor, and what is around it:"); e = uia.GetFocusedElement(); n = 0
        while e and n < 15: out.append(told(e, n)); e = walk.GetParentElement(e); n += 1
    except comtypes.COMError as x: out.append(f"no more: {x.hresult}")
    return "\n".join(out)
def disk(at): return {str(p.relative_to(at)): p.read_text() if p.is_file() else "folder" for p in sorted(at.rglob("*"))}
START = {"alpha.txt": "a", "bravo.txt": "b", "inner": "folder", "inner\\charlie.txt": "c"}
def setting(name, to):
    """One of the person's own settings of the Explorer, on a hosted machine alone. Read by each window as it opens."""
    if "CI" in os.environ: subprocess.run(["reg", "add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "/v", name, "/t", "REG_DWORD", "/d", str(to), "/f"], check=True, capture_output=True)
def endings(shown):
    """Whether a file's name is shown with its ending. Windows hides it unless the person says otherwise."""
    setting("HideFileExt", 0 if shown else 1)
def found(a, step):
    """A step on "~pattern" is one on the first line of a look that has it, after the row of alpha.txt if that is told."""
    if not step[1].startswith("~"): return step
    lines = c.look(a)[1].splitlines(); at = next((i for i, l in enumerate(lines) if "alpha" in l and "row" in l), 0) if step[1].startswith("~(field") else 0; lines = lines[at:]; hit = next((l for l in lines if re.search(step[1][1:], l)), None)
    if not hit: raise LookupError(f"nothing told is like {step[1]}")
    print(f"       {step[0]} on: {hit.strip()[:160]}", flush=True); return (step[0], re.search(r"\[?(e\d+)\]?", hit)[1], *step[2:])
c = start(full=True); endings(True)
if "CI" not in os.environ: sys.exit("this makes folders on C: and changes the Explorer's settings. Run it in CI")
def there(a):
    """Until a look tells the window's files. Before that the app itself isn't known, and no step would arrive."""
    end = time.time() + 20
    while time.time() < end:
        if "alpha" in (seen := c.look(a)[1]): return
        time.sleep(.2)
    raise LookupError(f"the window never told its files: {seen[:300]}")
def tried(name, *steps, keeps=True, allowed=None, tells=False, extra={}, closes=False, tree=False):
    """Steps, each a call of its own, as an agent would that looks at what came of the last one. `allowed` is what may be on the disk besides."""
    at = folder().resolve()
    # The tree tells no hidden folder, and the usual one for such files is in one. Right on C: it is among the first.
    if tree: at.rmdir(); at = pathlib.Path("C:/", "aaa-" + at.name); at.mkdir()
    (at / "inner").mkdir(); was = {**START, **extra}
    for file, holds in was.items():
        if holds != "folder": (at / file).write_text(holds)
    p = subprocess.Popen([BUILT / "Filebox.exe", how, str(at)], stdout=subprocess.PIPE, text=True); a = str(p.pid)
    try:
        there(a); said = []
        for step in steps:
            if step == "parts": print(parts(p.pid, "all"), flush=True); continue
            if step == "cursor": print(parts(p.pid), flush=True); continue
            if step == "look": print(c.look(a)[1][:6000], flush=True); continue
            if isinstance(step, float): time.sleep(step); continue
            ok, out, ms = c.act(a, *(step if isinstance(step, list) else [found(a, step)])); said.append(f"{step}: {'done' if ok else 'NOT DONE'} {ms} ms: {' '.join(out.split('Window now')[0].split())[:330]}")
            if tells: said.append("       now: " + " | ".join(l.strip() for l in out.splitlines() if "alpha" in l or "Rename" in l or "zulu" in l)[:500])
        time.sleep(.7); now = disk(at); ended = p.poll() is not None; got = p.stdout.readline().strip().replace(str(at), "FOLDER") if ended else None
        undone = [l for l in said if "NOT DONE" in l]
        if any("There is no app" in l for l in said): raise LookupError("a step didn't reach the app")
        if closes and not ended: print(f"FAIL {how}: {name}: the window didn't close", *said, sep="\n       ", flush=True); bad.append(name); return False
        same = now == was or allowed is not None and now == {**was, **allowed}
        print("ok  " if same or not keeps else "FAIL", f"{how}: {name}: ", "as it was" if now == was else f"on the disk: {now}", f"; the app got: {got}" if ended else "; the window is still open", *(f"\n       {l}" for l in said), sep="", flush=True); same or not keeps or bad.append(name); return not undone
    except Exception as e: print(f"FAIL {how}: {name}: the test itself: {type(e).__name__} {e}", flush=True); bad.append(name)
    finally: p.kill(); p.wait(); shutil.rmtree(at, ignore_errors=True)
A = "alpha.txt"
# First of all: that a step reaches this window at all. "As it was" says nothing otherwise, as in the first run.
if not tried("control: a row is chosen, and Cancel", ("click", A), ("click", "Cancel"), closes=True): print("THE STEPS DON'T REACH THE WINDOW: nothing else is tried"); c.close(); stop(); sys.exit(2)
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
FIELD = r"(field|area|combo) \"Name\".*"
tried("a text for the name's own field in the row", ("type", "~" + FIELD, "zulu.txt"), ("press", "return"), tells=True)
for do in ("open", "click"): tried(f"{do} on the name's own field in the row", (do, "~" + FIELD), 1.0, "cursor")
tried("a double click on a row", ("open", A), 1.0, keeps=False)
# The cursor stays in the path field when a row is clicked, so these keys open the menu of that field and never the row's.
tried("Select All in the menu of the path field", ("click", A), ("press", "shift+f10"), ("click", "Select All"), 1.0, tells=True)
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
tried("a search", ("type", "Search Box", "bravo"), 1.0, "look")
tried("a letter goes to the next row", ("click", A), ("press", "b"))
tried("Cancel", ("click", "Cancel"), closes=True)
tried("Escape", ("click", A), ("press", "escape"), closes=True)
if how == "open": tried("Open", ("click", A), ("click", "Open"), closes=True)
else:
    tried("Save", ("type", "File name:", "zulu.txt"), ("click", "Save"))
    tried("a file that is there is chosen, Save, and no", ("click", A), ("click", "Save"), 1.0, "look", ("click", "No"))
# The tree on the left, unfolded down to the folder: its rows can be written to as well.
setting("NavPaneExpandToCurrentFolder", 1); T = "~row .*made-up"
tried("the tree, unfolded to the folder", 1.5, "parts", "look", tree=True)
tried("a text is typed into the folder's row in the tree", 1.5, ("type", T, "zulu"), tells=True, tree=True)
tried("F2 on the folder in the tree, a letter, Return", 1.5, ("click", T), ("press", "f2"), "cursor", ("press", "z"), ("press", "return"), tells=True, tree=True)
tried("a slow second click on the folder in the tree, a letter, Return", 1.5, ("click", T), 1.2, ("click", T), 1.2, "cursor", ("press", "z"), ("press", "return"), tells=True, tree=True)
tried("Delete on the folder in the tree", 1.5, ("click", T), ("press", "delete"), 1.0, tree=True)
setting("NavPaneExpandToCurrentFolder", 0)
endings(False)
tried("files called Cancel.txt and No.pdf, endings hidden", "look", extra={"Cancel.txt": "x", "No.pdf": "y"})
c.close(); stop(); print(f"{len(bad)} changed files: {bad}"); sys.exit(bool(bad))
