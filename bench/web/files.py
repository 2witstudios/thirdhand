"""The Mac's windows for opening and saving a file, over a page in Chrome. A file's name in them is a text field, and typing there could rename it."""
import pathlib, re, shutil, subprocess, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
from mcp import *; from web import Web, front_app
bad = []; SETTING = "NSNavPanelFileListModeForOpenMode2"
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:3000]}"), flush=True); ok or bad.append(name)
def until(what, seconds=5):
    end = time.time() + seconds
    while not (got := what()) and time.time() < end: time.sleep(.1)
    return got
start(refuse_all=True); c = Client(); w = None; home = pathlib.Path.home()
file, folder = home / "a-made-up-file.txt", home / "a-made-up-folder"; file.write_text("made up"); folder.mkdir(exist_ok=True)
# The window for saving begins with another folder: the same two there.
saved = home / "Downloads"; (saved / file.name).write_text("made up"); (saved / folder.name).mkdir(parents=True, exist_ok=True)
# The same name twice, a long list, and a place that isn't under the home folder.
far = pathlib.Path("/Users/Shared/a-made-up-place"); right, other, far_one = folder / "deep/er/proof.txt", folder / "deep/other/proof.txt", far / "proof.txt"; many = [folder / f"many/file {n}.txt" for n in range(100, 400)]
for n, f in enumerate([right, other, far_one, *many]): f.parent.mkdir(parents=True, exist_ok=True); f.write_text("." * (n + 1))
there = lambda: (all((at / file.name).exists() and (at / file.name).read_text() == "made up" for at in (home, saved)), all((at / folder.name).is_dir() for at in (home, saved)), [p.name for at in (home, saved) for p in at.iterdir() if "written over" in p.name])
def refs(name): return re.findall(rf'\[(e\d+)\] (\w+) "{re.escape(name)}', c.look(a)[1])
def window(button): return until(lambda: f'button "{button}"' in c.look(a)[1])
def never_written(at):
    seen = until(lambda: refs(file.name)) or []; check(f"{at}: the file is in the list", seen, inside())
    check(f"{at}: no name is a text field", seen and not [r for name in (file.name, folder.name) for r in refs(name) if r[1] in ("textfield", "textarea", "combobox")], seen)
    tried = [c.act(a, ("type", to, "written over"))[:2] for name in (file.name, folder.name) for to in [name, *(r for r, _ in refs(name))]]
    check(f"{at}: typing into a name is refused", tried and not any(ok for ok, _ in tried), tried)
    time.sleep(.5); check(f"{at}: the names on disk are what they were", there() == (True, True, []), there())
def inside():
    """What the window shows besides its sidebar."""
    all = c.look(a)[1].partition('\nwindow "')[0].splitlines(); return "\n".join(all[next((n for n, l in enumerate(all) if "view\"" in l and "[e" not in l), 0) :])
def view(is_):
    """Its button doesn't open from behind, so a new Chrome is told which one to show."""
    subprocess.run(["defaults", "write", "com.google.Chrome", SETTING, "-int", str(is_)] if is_ else ["defaults", "delete", "com.google.Chrome", SETTING], capture_output=True)
def opened():
    c.act(a, ("click", (re.search(r'\[(e\d+)\] button "Screenshots', c.look(a)[1]) or [0, "Screenshots"])[1])); check("the window for a file opens", window("Cancel"), c.look(a)[1])
def cancelled():
    ok, out, _ = c.act(a, ("click", "Cancel")); check("the window closes", until(lambda: 'button "Cancel"' not in c.look(a)[1]), out)
def chosen(at, f, first=False):
    """The page says which one it got, by its size: a wrong one can have the right name."""
    first or opened(); began = time.time(); ok, out, _ = c.act(a, ("choose", "Open", str(f))); took = time.time() - began
    if first and not ok and "open it again" in out: print(f"...  {at}: the first window has no way there", flush=True); cancelled(); return chosen(at + ", opened again", f)
    size = f.stat().st_size
    got = until(lambda: w.state["files"] == [f.name] and w.state["sizes"] == [size]); check(f"{at}: by its full path, {f.parent.name}/{f.name} ({took:.1f} s)", ok and got, (out[:100], re.findall(r'row "([^"]*)', c.look(a)[1])[:14], w.state["files"], w.state["sizes"], size, inside()))
    if not ok: c.act(a, ("click", "Cancel"))
try:
    for name, number in (("icons", 3), ("a list", 2), ("columns", 1)):
        view(number); w = Web(); a = str(w.pid); opened(); print(f"...  {name}: " + inside()[:150].replace("\n", " /"), flush=True)
        ok, out, _ = c.act(a, ("press", "cmd+shift+g")); check("a key isn't given to the app's menu instead", not ok and "Nothing was pressed" in out and "Find in page" not in out, out)
        never_written(name); ok, out, _ = c.act(a, ("click", file.name)); check(f"{name}: a file is selected by a click, and read back", ok and re.search(r'button "Open"(?! disabled)', c.look(a)[1]), out[:400] + inside())
        check("Chrome never came forward", not front_app().endswith(f" {w.pid}"), front_app())
        ok, out, _ = c.act(a, ("click", "Open")); check(f"{name}: Open alone is refused, whatever is selected", not ok and "nothing was pressed" in out and w.state["files"] == [], out[:400])
        for path in ("/private/tmp", str(file) + "x"): ok, out, _ = c.act(a, ("choose", "Open", path)); check(f"{name}: a file it can't show is refused, and the window stays", not ok and w.state["files"] == [] and 'button "Cancel"' in out, out[:400])
        if number == 1: cancelled()
        else: chosen(f"{name}, from the first window", far_one if number == 3 else right, True)
        for f in {3: (right, other), 2: (right, far_one), 1: (far_one, many[250], other)}[number]: chosen(name, f)
        check("Chrome never came forward by that", not front_app().endswith(f" {w.pid}"), front_app())
        if number > 1: w.close(); w = None
    ok, out, _ = c.act(a, ("menu", "File > Save Page As…")); check("the window for saving opens", ok and window("Save"), out)
    shown = c.look(a)[1].partition('\nwindow "')[0]; field = re.search(r'\[(e\d+)\] textfield(?! "search")(.*)', shown); check("it has a field for the new name", field, shown)
    if field: ok, out, _ = c.act(a, ("type", field[1], "a new name")); check("the new name can be typed", ok, (field[0], out))
    c.act(a, ("click", "show more options")); until(lambda: refs(file.name), 3)
    never_written("the window for saving") if refs(file.name) else print("-    the window for saving shows no files yet: " + " / ".join(l.strip() for l in inside().splitlines()[-25:]))
    cancelled(); check("the names on disk at the end", there() == (True, True, []), there())
finally:
    if w: w.close()
    view(None); start(); file.unlink(missing_ok=True); (saved / file.name).unlink(missing_ok=True); (saved / folder.name).rmdir(); shutil.rmtree(folder, ignore_errors=True); shutil.rmtree(far, ignore_errors=True)
print(f"{len(bad)} failed"); sys.exit(bool(bad))
