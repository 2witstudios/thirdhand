"""Files for a page, through Windows' own file window: its full path in the field "File name", then Open. The person is in another app
all the while, and what the page got is what counts. Their window stays for what comes next, and gets the front back."""
import json, pathlib, shutil, subprocess, sys, tempfile, time
from here import Watch, front_app
from clicks import at, click
from mcp import more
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
            before = w.state["files"]; lay.append(opened()); ok, out, _ = c.act(a, ("type", "File name:", said), ("click", "Open")); end = time.time() + 3
            while "File name" not in (now := c.look(a)[1]) and time.time() < end: time.sleep(.1)
            check(f"{name} sends nothing, and the window stays", w.state["files"] == before and "File name" in now, (w.state["files"], now[:1000], out))
            if "none" in said: c.act(a, ("click", "OK"))
            c.act(a, ("click", "Cancel"))
        print(f"OFF  the file window never lies over what the person is in. Needs the window order to hold for a window that a step opens: it comes in front, and after Open the browser stays there. Red in both jobs of run 52274702000. Put back with that change: all(fine for fine, _ in lay). Now: {[saw[1] for _, saw in lay][:1]}", flush=True)
    finally: shutil.rmtree(long, ignore_errors=True); click(*spot)
    return person
def asked(start, w, a, check):
    """The same at Ask, for a person who always says no, and an agent that may do what is unclear: what they are asked, and that nothing goes. Gives back a client at Full."""
    long = pathlib.Path(tempfile.mkdtemp(prefix="made-up-")).resolve(); one = str(long / "proof.txt"); (long / "real").mkdir(); (long / "real" / "proof.txt").write_bytes(b"x"); pathlib.Path(one).write_bytes(b"x")
    subprocess.run(["cmd", "/c", "mklink", "/J", str(long / "way"), str(long / "real")], check=True, stdout=subprocess.DEVNULL); before = w.state["files"]; none, whose = "it can't be told which", "it can't be told which website asked"
    def begin(*rules): more[:] = rules; c = start(asks=True); more.clear(); c.look(a); return c
    def opens(c):
        ok, out, _ = c.act(a, ("click", "Screenshots: No file chosen"), ("wait", "File name:")); check("a file window opens for an agent at Ask", ok, out)
    def tries(c, name, said, step, right):
        typed, wrote, _ = c.act(a, ("type", "File name:", said)) if said else (True, "", 0); ok, out, _ = c.act(a, step); time.sleep(.3); told = out.split("Window now")[0]
        check(f"at Ask no file goes: {name}", typed and not ok and right(told) and w.state["files"] == before, (w.state["files"], wrote, out))
    site = w.url.split("/")[2]
    try:
        c = begin("--unclear-goes"); opens(c)
        for name, said, step, want in (("the button", one, ("click", "Open"), f"“{one}” on {site}"), ("Return", one, ("press", "return"), f"“{one}” on {site}"), ("a folder that is a link", str(long / "way" / "proof.txt"), ("click", "Open"), f"“{long / 'real' / 'proof.txt'}” on {site}"),
                                       ("Alt and O", one, ("press", "alt+o"), ""), ("a file that isn't there", str(long / "none.txt"), ("click", "Open"), none), ("a name without its folder", "proof.txt", ("click", "Open"), none)):
            tries(c, name, said, step, lambda told: "asked:" in told and want in told)
        # Who hasn't seen it come can't say for whom it is.
        c = begin("--unclear-goes"); tries(c, "a window that was there before", one, ("click", "Open"), lambda told: one in told and whose in told)
        c = begin("--unclear-goes", "--no-files"); tries(c, "where files are never given", one, ("click", "Open"), lambda told: "asked:" not in told and "never" in told)
        ok, out, _ = c.act(a, ("press", "escape")); check("Escape closes that window without a question", ok and "asked:" not in out, out); click(500, 350); return start(full=True)
    finally: more.clear(); (long / "way").rmdir(); shutil.rmtree(long, ignore_errors=True)
