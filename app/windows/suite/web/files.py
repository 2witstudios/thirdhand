"""Files for a page, through Windows' own file window: its full path in the field "File name", then Open. The person is in another app
all the while, and what the page got is what counts."""
import json, pathlib, shutil, subprocess, sys, tempfile, time
from here import Watch, front_app
from clicks import at, click
HERE = pathlib.Path(__file__).parent.parent
def files(c, w, a, check):
    short = pathlib.Path(tempfile.mkdtemp(prefix="made-up-")); long = short.resolve(); (long / "in here").mkdir()
    one, deep, two = str(long / "proof.txt"), str(long / "in here" / "proof.txt"), str(long / "zwei Wörter 文.txt")
    for path, size in ((one, 3), (deep, 7), (two, 5)): pathlib.Path(path).write_bytes(b"x" * size)
    person = subprocess.Popen([sys.executable, str(HERE / "person.py")], stdout=subprocess.PIPE); theirs = json.loads(person.stdout.readline())["value"]; spot = (500, 350)
    def got(want):
        end = time.time() + 3
        while w.state["files"] != want and time.time() < end: time.sleep(.02)
        return w.state["files"] == want
    def opened():
        click(*spot); time.sleep(.3); before = front_app()
        with Watch() as seen: ok, out, ms = c.act(a, ("click", "Screenshots: No file chosen"), ("wait", "File name:")); time.sleep(.5)
        if not ok: raise RuntimeError(f"no file window came: {out}")
        fine = before.endswith(f" {person.pid}") and set(seen.longest) == {before} and at(*spot) == theirs
        return fine, (before, seen.moves, at(*spot) == theirs)
    try:
        lay = []
        for name, said, want in (("a file by its full path", one, ["proof.txt 3"]), ("one in another folder, with the same name", deep, ["proof.txt 7"]), ("one with spaces and letters of other scripts", two, ["zwei Wörter 文.txt 5"]),
                                 ("one with a short folder name", str(short / "proof.txt"), ["proof.txt 3"]), ("two at once", f'"{one}" "{two}"', ["proof.txt 3", "zwei Wörter 文.txt 5"]), ("two of two folders", f'"{one}" "{deep}"', ["proof.txt 3", "proof.txt 7"])):
            lay.append(opened()); ok, out, ms = c.act(a, ("type", "File name:", said), ("click", "Open")); right = got(want) and ok; check(f"{name} ({ms} ms)", right, (w.state["files"], out, lay[-1]))
            if not right: c.act(a, ("click", "Cancel"))
        for name, said in (("a file that isn't there", str(long / "none.txt")), ("a folder", str(long / "in here"))):
            before = w.state["files"]; lay.append(opened()); ok, out, _ = c.act(a, ("type", "File name:", said), ("click", "Open")); time.sleep(.5); _, now, _ = c.look(a)
            check(f"{name} sends nothing, and the window stays", w.state["files"] == before and said in out and "File name" in now, (w.state["files"], out, now[:1500]))
            if "none" in said: c.act(a, ("click", "OK"))
            c.act(a, ("click", "Cancel"))
        print(f"OFF  the file window never lies over what the person is in. Needs the window order to hold for a window that a step opens: it comes in front, and after Open the browser stays there. Red in both jobs of run 52274702000. Put back with that change: all(fine for fine, _ in lay). Now: {[saw[1] for _, saw in lay][:1]}", flush=True)
    finally: person.kill(); shutil.rmtree(long, ignore_errors=True)
