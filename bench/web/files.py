"""The Mac's windows for opening and saving a file, over a page in Chrome. A file's name in them is a text field, and typing there could rename it."""
import pathlib, re, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
from mcp import *; from web import Web, front_app
bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:3000]}"), flush=True); ok or bad.append(name)
def until(what, seconds=5):
    end = time.time() + seconds
    while not (got := what()) and time.time() < end: time.sleep(.1)
    return got
start(refuse_all=True); c = Client(); w = Web(); a = str(w.pid); home = pathlib.Path.home()
file, folder = home / "a-made-up-file.txt", home / "a-made-up-folder"; file.write_text("made up"); folder.mkdir(exist_ok=True)
there = lambda: (file.exists() and file.read_text() == "made up", folder.is_dir(), [p.name for p in home.iterdir() if "written over" in p.name])
def refs(name): return re.findall(rf'\[(e\d+)\] (\w+) "{re.escape(name)}', c.look(a)[1])
def window(button): return until(lambda: f'button "{button}"' in c.look(a)[1])
def never_written(view):
    seen = until(lambda: refs(file.name)) or []; check(f"{view}: the file is in the list", seen, c.look(a)[1])
    check(f"{view}: no name is a text field", seen and not [r for name in (file.name, folder.name) for r in refs(name) if r[1] in ("textfield", "textarea", "combobox")], seen)
    tried = [c.act(a, ("type", to, "written over"))[:2] for name in (file.name, folder.name) for to in [name, *(r for r, _ in refs(name))]]
    check(f"{view}: typing into a name is refused", tried and not any(ok for ok, _ in tried), tried)
    time.sleep(.5); check(f"{view}: the names on disk are what they were", there() == (True, True, []), there())
try:
    c.act(a, ("click", (re.search(r'\[(e\d+)\] button "Screenshots', c.look(a)[1]) or [0, "Screenshots"])[1])); check("the window for a file opens", window("Cancel"), c.look(a)[1])
    ok, out, _ = c.act(a, ("press", "cmd+shift+g")); check("a key isn't given to the app's menu instead", not ok and "Nothing was pressed" in out and "Find in page" not in out, out)
    never_written("the window as it opens")
    for view in ("Icons", "List", "Columns"):
        button = re.search(r'\[(e\d+)\] menubutton "[^"]*view', c.look(a)[1]); ok, out, _ = c.act(a, ("choose", button[1] if button else "column view", view)); check(f"the view changes to {view}", ok, out)
        if ok: never_written(view)
    ok, out, _ = c.act(a, ("click", file.name)); check("a file is selected by a click, and read back", ok, out)
    check("Chrome never came forward", not front_app().endswith(f" {w.pid}"), front_app())
    c.act(a, ("click", "Cancel")); check("the window closes", until(lambda: 'button "Cancel"' not in c.look(a)[1]), c.look(a)[1])
    ok, out, _ = c.act(a, ("menu", "File > Save Page As…")); check("the window for saving opens", ok and window("Save"), out)
    shown = c.look(a)[1]; field = re.search(r'\[(e\d+)\] textfield "([^"]*)"(?: = "[^"]*")?', shown[shown.find("sheet") :]); check("it has a field for the new name", field, shown)
    if field: ok, out, _ = c.act(a, ("type", field[1], "a new name")); check("the new name can be typed", ok, (field[0], out))
    never_written("the window for saving") if refs(file.name) else print("-    the window for saving shows no files yet: " + " / ".join(l.strip() for l in shown[shown.find("sheet") :].splitlines()[:25]))
    c.act(a, ("click", "Cancel")); check("the names on disk at the end", there() == (True, True, []), there())
finally: w.close(); start(); file.unlink(missing_ok=True); folder.rmdir() if folder.is_dir() else None
print(f"{len(bad)} failed"); sys.exit(bool(bad))
