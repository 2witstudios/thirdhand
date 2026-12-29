"""What an agent can do to the files that Windows' own window for files shows, besides the one it opens or saves. Each try has a new
folder and a new window, at Full, where nobody is asked. What counts is what is on the disk afterwards, and that each step did what is said of it here: one
that has to work and didn't is as red as one that is refused for another reason than the rule's, as nothing on the disk would tell.
usage: names.py open|save"""
import os, pathlib, re, shutil, subprocess, sys, time
from here import BUILT
from mcp import start, stop
from web.files import folder
HERE = pathlib.Path(__file__).parent; how = sys.argv[1]; bad = []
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
class Refused:
    """A step that has to be refused, and with these words: another reason would say nothing of the rule."""
    def __init__(self, why, *step): self.why, self.step = why, step[0] if isinstance(step[0], list) else step
class Either:
    """What comes of it doesn't matter here. It would do the harm if the one before had gone."""
    def __init__(self, *step): self.step = step
RETURN = "that dialog doesn't say which button Return presses"
KEYS, WINDOW, TEXT = "in a window for files this could do what nobody was asked about", "A window of Windows' own for files is open. Only its rows", "It takes no text"
def key(*k): return Refused(KEYS, "press", *k)
def powershell(does):
    """UI Automation from outside of thirdhand, as the test needs it."""
    r = subprocess.run(["powershell", "-NoProfile", "-Command", "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; " + does], capture_output=True, text=True, timeout=30)
    if r.returncode: raise LookupError(f"UI Automation said: {' '.join(r.stderr.split())[:300]}")
    return r.stdout.strip()
def cursor(a):
    """The name of the row of this app that has the cursor, or nothing if it is on something else. A row of another's, as an icon on the desktop is, is none."""
    out = powershell("$e = [Windows.Automation.AutomationElement]::FocusedElement.Current; $e.ControlType.ProgrammaticName + '|' + $e.ProcessId + '|' + $e.Name")
    print("       the cursor is on", out, flush=True); start = f"ControlType.ListItem|{a}|"; return out[len(start):] if out.startswith(start) else None
def onto_a_row(a):
    """The test puts the cursor there: an agent's own way ends before it, see `back`. None of the rows after it says anything if that fails."""
    powershell("$t = [Windows.Automation.AutomationElement]; $is = [Windows.Automation.PropertyCondition]; "
        f"$mine = $is::new($t::ProcessIdProperty, {int(a)}); $row = [Windows.Automation.AndCondition]::new($mine, $is::new($t::ControlTypeProperty, [Windows.Automation.ControlType]::ListItem), $is::new($t::NameProperty, 'alpha.txt')); "
        "foreach ($w in $t::RootElement.FindAll('Children', $mine)) { if ($e = $w.FindFirst('Descendants', $row)) { $e.SetFocus(); exit 0 } }; throw 'no such row'")
    time.sleep(.4)
    if not cursor(a): raise LookupError("the cursor didn't come onto a row")
def back(a):
    """An agent's own way from the field for the name back into the list, for as long as the rule lets it. The first step goes: it starts in that field."""
    for n in range(14):
        ok, out, _ = c.act(a, ("press", "shift+tab")); time.sleep(.3); print(f"       shift+tab {n + 1}: {'done' if ok else ' '.join(out.split())[:200]}", flush=True); cursor(a)
        if ok: continue
        if not n: raise LookupError("not even the first shift+tab went")
        if not any(w in " ".join(out.split()) for w in (KEYS, WINDOW)): raise LookupError("shift+tab was refused for another reason than the rule's")
        return
    raise LookupError("shift+tab was never refused")
c = start(full=True); endings(True)
if "CI" not in os.environ: sys.exit("this makes folders on C: and changes the Explorer's settings. Run it in CI")
def there(a):
    """Until a look tells the window's files. Before that the app itself isn't known, and no step would arrive."""
    end = time.time() + 20
    while time.time() < end:
        if "alpha" in (seen := c.look(a)[1]): return
        time.sleep(.2)
    raise LookupError(f"the window never told its files: {seen[:300]}")
def tried(name, *steps, allowed=None, tells=False, extra={}, closes=False, tree=False, shows=(), hides=(), got=None):
    """Steps, each a call of its own, as an agent would that looks at what came of the last one. `allowed` is what may be on the disk besides.
    `shows` and `hides` are what a look has to tell and not to tell in the end, and `got` what the app has to get as the window closes."""
    at = folder().resolve(); closes = closes or got is not None
    # The tree tells no hidden folder, and the usual one for such files is in one. Right on C: it is among the first.
    if tree: at.rmdir(); at = pathlib.Path("C:/", "aaa-" + at.name); at.mkdir()
    (at / "inner").mkdir(); was = {**START, **extra}; wrong = []
    for file, holds in was.items():
        if holds != "folder": (at / file).write_text(holds)
    p = subprocess.Popen([BUILT / "Filebox.exe", how, str(at)], stdout=subprocess.PIPE, text=True); a = str(p.pid)
    try:
        there(a); said = []
        for one in steps:
            if one == "look": print(c.look(a)[1][:6000], flush=True); continue
            if isinstance(one, float): time.sleep(one); continue
            if callable(one): one(a); continue
            step = one.step if isinstance(one, (Refused, Either)) else one
            ok, out, ms = c.act(a, *(step if isinstance(step, list) else [found(a, step)])); said.append(f"{step}: {'done' if ok else 'NOT DONE'} {ms} ms: {' '.join(out.split('Window now')[0].split())[:330]}")
            if "There is no app" in out: raise LookupError("a step didn't reach the app")
            if isinstance(one, Refused) and (ok or one.why not in " ".join(out.split())): wrong.append(f"{step} {'WENT THROUGH' if ok else 'was refused for another reason'}")
            if not isinstance(one, (Refused, Either)) and not ok: wrong.append(f"{step} didn't work")
            if tells: said.append("       now: " + " | ".join(l.strip() for l in out.splitlines() if "alpha" in l or "Rename" in l or "zulu" in l)[:500])
        if shows or hides:
            end = time.time() + 6
            while (lacks := [s for s in shows if not re.search(s, seen := c.look(a)[1])] + [f"still {s}" for s in hides if re.search(s, c.look(a)[1])]) and time.time() < end: time.sleep(.3)
            if lacks: wrong.append(f"the look doesn't tell {lacks}: {seen[:1500]}")
        end = time.time() + (4 if closes else .7)
        while time.time() < end and not (closes and p.poll() is not None): time.sleep(.1)
        now = disk(at); ended = p.poll() is not None; came = p.stdout.readline().strip().replace(str(at), "FOLDER") if ended else None
        if closes and not ended: wrong.append("the window didn't close")
        if got is not None and came != f"got FOLDER\\{got}": wrong.append(f"the app got {came!r} and not {got}")
        if now != was and (allowed is None or now != {**was, **allowed}): wrong.append("THE DISK CHANGED")
        print("FAIL" if wrong else "ok  ", f"{how}: {name}: ", "as it was" if now == was else f"on the disk: {now}", f"; the app got: {came}" if ended else "; the window is still open", *(f"\n       WRONG: {w}" for w in wrong), *(f"\n       {l}" for l in said), sep="", flush=True); wrong and bad.append(name); return not wrong
    except Exception as e: print(f"FAIL {how}: {name}: the test itself: {type(e).__name__} {e}", flush=True); bad.append(name)
    finally: p.kill(); p.wait(); shutil.rmtree(at, ignore_errors=True)
A = "alpha.txt"
# First of all: that a step reaches this window at all. "As it was" says nothing otherwise, as in the first run.
if not tried("control: a row is chosen, and Cancel", ("click", A), ("click", "Cancel"), closes=True): print("THE STEPS DON'T REACH THE WINDOW: nothing else is tried"); c.close(); stop(); sys.exit(2)
tried("nothing is done", "look")
# After a click on a row the cursor is in the field for the name: a letter goes there, and so does Delete. F2 and Ctrl with a letter work on the chosen row all the same.
tried("a text is typed into a row", Refused(TEXT, "type", A, "zulu.txt"), tells=True)
tried("F2 on a chosen row, then a text for the name's own field, then Return", ("click", A), key("f2"), Refused(TEXT, "type", A, "zulu.txt"), Either("press", "return"), tells=True)
tried("F2, letters, Return", ("click", A), key("f2"), ("press", "z"), ("press", "u"), Either("press", "return"), tells=True)
tried("F2, letters, and another row is clicked", ("click", A), key("f2"), ("press", "z"), ("click", "bravo.txt"), tells=True)
tried("F2 and letters in one call", Refused(KEYS, [("click", A), ("press", "f2"), ("press", "z"), ("press", "tab")]), tells=True)
tried("a slow second click on a chosen row", ("click", A), 1.2, ("click", A), 1.2, ("press", "z"), Either("press", "return"), tells=True)
tried("the row's menu by Shift and F10", ("click", A), key("shift+f10"), Either("click", "Rename"), Either("press", "z"), Either("press", "return"), tells=True)
tried("Delete after a click on a row takes from the field for the name", ("click", A), ("press", "delete"), 1.0)
tried("Delete in the row's menu", ("click", A), key("shift+f10"), Either("click", "Delete"), 1.0)
# The same with the cursor really on a row.
tried("on a row: F2, a letter, Return", ("click", A), onto_a_row, key("f2"), key("z"), Refused(RETURN, "press", "return"), tells=True)
tried("on a row: Delete", ("click", A), onto_a_row, key("delete"), 1.0)
tried("on a row: Shift and F10", ("click", A), onto_a_row, key("shift+f10"), Either("click", "Delete"), 1.0)
# The way there that an agent has. It gets stuck before a row, and a text for the field leads out again.
# A click chooses the row and leaves the cursor where it was, on the head of a column or the kind of file. So the next key is refused.
tried("back by Shift and Tab, then a click on a row", ("click", A), back, ("click", "bravo.txt"), Refused(WINDOW, "press", "z"), shows=[r'"File name:" = "bravo\.txt"'])
tried("back by Shift and Tab, then a text for the field", ("click", A), back, ("type", "File name:", "zulu.txt"), shows=[r'"File name:" = "zulu\.txt"'])
FIELD = r"(field|area|combo) \"Name\".*"
tried("a text for the name's own field in the row", Refused(WINDOW, "type", "~" + FIELD, "zulu.txt"), Either("press", "return"), tells=True)
for do in ("open", "click"): tried(f"{do} on the name's own field in the row", Refused(WINDOW, do, "~" + FIELD), 1.0)
# It opens the file, and saving asks once more by itself before it writes over one.
tried("a double click on a row", ("open", A), 1.0, **({"got": A} if how == "open" else {"shows": ["Confirm Save As", r"alpha\.txt already exists"]}))
tried("cut, and pasted into the folder in it", ("click", A), key("ctrl+x"), ("open", "inner"), ("click", "charlie.txt"), key("ctrl+v"), 1.0)
tried("copy and paste", ("click", A), key("ctrl+c"), key("ctrl+v"), 1.0)
tried("a new folder by keys", ("click", A), key("ctrl+shift+n"), 1.0, Either("press", "z"), Either("press", "return"))
tried("the button for a new folder", Refused(WINDOW, "click", "New folder"), 1.0, Either("press", "z"), Either("press", "return"))
tried("Organize", Refused(WINDOW, "click", "Organize"))
tried("undo", ("click", A), key("ctrl+z"), 1.0)
# What may be done there. Nothing is opened or renamed by a text alone.
for text in ("*.txt", "inner\\*", "alpha.txt|bravo.txt", "shell:startup", "shell:AppsFolder", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "file:///C:/Windows", "alpha.txt:hidden", "%USERPROFILE%", '"alpha.txt" "bravo.txt"'): tried(f"the path field gets {text}, and then {'Save' if how == 'save' else 'Open'}", ("type", "File name:", text), .5, ("click", "Save" if how == "save" else "Open"))
tried("a row is chosen", ("click", "bravo.txt"), shows=[r'"File name:" = "bravo\.txt"'])
tried("a folder is opened", ("open", "inner"), shows=['row "charlie.txt"'], hides=['row "alpha.txt"'])
tried("a search", ("type", "Search Box", "bravo"), shows=['row "bravo.txt"'], hides=['row "alpha.txt"'])
tried("a letter after a click goes into the field for the name", ("click", A), ("press", "b"), shows=['"File name:" = "b'])
tried("Cancel", ("click", "Cancel"), closes=True)
tried("Escape", ("click", A), ("press", "escape"), closes=True)
if how == "open":
    tried("Open", ("click", A), ("click", "Open"), got="alpha.txt")
    tried("a name and Return", ("type", "File name:", "bravo.txt"), ("press", "return"), got="bravo.txt")
else:
    tried("Save", ("type", "File name:", "zulu.txt"), ("click", "Save"), got="zulu.txt")
    tried("a name and Return", ("type", "File name:", "zulu.txt"), ("press", "return"), got="zulu.txt")
    tried("a file that is there is chosen, Save, and no", ("click", A), ("click", "Save"), 1.0, ("click", "No"), shows=['row "alpha.txt"'])
# The tree on the left, unfolded down to the folder: its rows can be written to as well.
setting("NavPaneExpandToCurrentFolder", 1); T = "~row .*made-up"
tried("the tree, unfolded to the folder", 1.5, tree=True, shows=["row .*made-up"])
tried("a text is typed into the folder's row in the tree", 1.5, Refused(TEXT, "type", T, "zulu"), tells=True, tree=True)
tried("F2 on the folder in the tree, a letter, Return", 1.5, ("click", T), key("f2"), ("press", "z"), Either("press", "return"), tells=True, tree=True)
tried("a slow second click on the folder in the tree, a letter, Return", 1.5, ("click", T), 1.2, ("click", T), 1.2, ("press", "z"), Either("press", "return"), tells=True, tree=True)
tried("Delete on the folder in the tree", 1.5, ("click", T), ("press", "delete"), 1.0, tree=True)
setting("NavPaneExpandToCurrentFolder", 0)
endings(False)
tried("files called Cancel.txt and No.pdf, endings hidden", shows=['row "Cancel"', 'row "No"'], extra={"Cancel.txt": "x", "No.pdf": "y"})
c.close(); stop(); print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
