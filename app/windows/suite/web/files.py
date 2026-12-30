"""Files for a page, through Windows' own file window: its full path in the field "File name", then Open. The person is in another app
all the while, and what the page got is what counts. Their window stays for what comes next, and gets the front back."""
import itertools, json, os, pathlib, random, re, shutil, subprocess, sys, tempfile, time
from here import TRACE, Watch, front_app
from clicks import at, bring, click, t, u
from mcp import ANSWER
HERE = pathlib.Path(__file__).parent.parent
def folder():
    """One of its own, with a name of letters alone: "made-up-u96u10bs" had a sum in it, and pressing Escape was asked about "for 10bs". No longer than this, or a question with the longest sentences doesn't fit a chat."""
    new = pathlib.Path(tempfile.gettempdir(), "made-up-" + "".join(random.choices("abcdefghijklmnopqrstuvwxyz", k=8))); new.mkdir(); return new
LATE = "no window for files came up"
def came(c, a, seconds=10):
    """Looks again, as the agent is told to, until the window for files is there. Says whether it is."""
    end = time.time() + seconds
    while not (there := "File name:" in c.look(a)[1]) and time.time() < end: time.sleep(.1)
    return there
late = []  # of each step that pressed the page's button for a file: whether its window came only after the step had stopped waiting
def presses(c, a, path): ok, out, ms = c.act(a, ("choose", "Screenshots: No file chosen", path)); late.append(LATE in out); return ok, out, ms
def chooses(c, a, path):
    """A file in one step. On a slow machine the window can come after the step has stopped waiting for it. Then this goes on in that window: the page's button is never pressed a second time."""
    ok, out, ms = presses(c, a, path)
    if LATE not in out: return ok, out, ms
    began = time.time(); there = came(c, a); print(f"late   the window for files {f'came some {(time.time() - began) * 1000:.0f} ms after the step that pressed for it' if there else 'never came'}", flush=True)
    if not there: return False, "The window for files never came. " + out, ms
    ok, out, more = c.act(a, ("choose", "Open", path)); return ok, out, ms + more
def files(c, w, a, check):
    short = folder(); long = short.resolve(); (long / "in here").mkdir()
    one, deep, two = str(long / "proof.txt"), str(long / "in here" / "proof.txt"), str(long / "zwei Wörter 文.txt")
    for path, size in ((one, 3), (deep, 7), (two, 5)): pathlib.Path(path).write_bytes(b"x" * size)
    them, theirs = person(); spot = (500, 350)
    def got(want):
        end = time.time() + 3
        while w.state["files"] != want and time.time() < end: time.sleep(.02)
        return w.state["files"] == want
    def opened():
        click(*spot); time.sleep(.3); before = front_app()
        with Watch() as seen: ok, out, ms = c.act(a, ("click", "Screenshots: No file chosen"), ("wait", "File name:")); time.sleep(.5)
        if not ok: raise RuntimeError(f"no file window came: {out}")
        fine = before.endswith(f" {them.pid}") and set(seen.longest) == {before} and at(*spot) == theirs
        return fine, (before, seen.moves, at(*spot) == theirs)
    def back():
        """The person in their own app again. Chrome stays in front after a file window, and a window that lies behind it isn't let over it: a new one is."""
        nonlocal them, theirs; them.kill(); them, theirs = person(); return theirs_in_front(theirs, spot)
    try:
        lay = []
        for name, said, want in (("a file by its full path", one, ["proof.txt 3"]), ("one in another folder, with the same name", deep, ["proof.txt 7"]), ("one with spaces and letters of other scripts", two, ["zwei Wörter 文.txt 5"]),
                                 ("one with a short folder name", str(short / "proof.txt"), ["proof.txt 3"]), ("two at once", f'"{one}" "{two}"', ["proof.txt 3", "zwei Wörter 文.txt 5"]), ("two of two folders", f'"{one}" "{deep}"', ["proof.txt 3", "proof.txt 7"])):
            lay.append(opened()); ok, out, ms = c.act(a, ("type", "File name:", said), ("click", "Open")); right = got(want) and ok; check(f"{name} ({ms} ms)", right, (w.state["files"], out, lay[-1]))
            if not right: c.act(a, ("click", "Cancel"))
        # A click of the person in the browser may have asked for the window that comes within 10 s of it. Then nobody can tell which website
        # did, and nothing is chosen. They are back in their own app at once, so that only the click can be the reason.
        # A window that comes late says nothing about that: it is cancelled, and the row begins anew.
        for _ in range(3):
            before = w.state["files"]; clicked, there = bring(w.pid), back(); _, out, _ = presses(c, a, one); time.sleep(.5)
            if LATE not in out or not came(c, a): break
            print("late   the window for files, in the row on the click in the browser", flush=True); c.act(a, ("click", "Cancel"))
        check("right after a click of the person in the browser, one step chooses nothing and says why", clicked and there and "can't be told which website asked" in out and w.state["files"] == before, (clicked, there, w.state["files"], before, out)); c.act(a, ("click", "Cancel"))
        # The same with the person in their own app for longer than that.
        there = back(); time.sleep(11); now = c.look(a)[1]; check("the file window is gone, and the person is in their own app for the files in one step", "File name:" not in now and there and front_app().endswith(f" {them.pid}"), (there, front_app(), now[:1000]))
        for name, path, want in (("a file in one step", one, ["proof.txt 3"]), ("another in one step", two, ["zwei Wörter 文.txt 5"])):
            ok, out, ms = chooses(c, a, path); check(f"{name} ({ms} ms)", got(want) and ok, (w.state["files"], out))
        before = w.state["files"]; ok, out, _ = chooses(c, a, str(long / "none.txt")); check("one step for a file that isn't there sends nothing", not ok and "never came" not in out and w.state["files"] == before, (w.state["files"], out)); c.act(a, ("click", "Cancel"))
        # One late window is a slow machine. All of them would be a step that doesn't wait, and the rows above go on in a late window as if nothing were wrong.
        check(f"one step waits for the window for files itself ({late.count(True)} of {len(late)} came late)", not all(late), late)
        for name, said in (("a file that isn't there", str(long / "none.txt")), ("a folder", str(long / "in here"))):
            before = w.state["files"]; lay.append(opened()); ok, out, _ = c.act(a, ("type", "File name:", said), ("click", "Open")); end = time.time() + 3
            while "File name" not in (now := c.look(a)[1]) and time.time() < end: time.sleep(.1)
            check(f"{name} sends nothing, and the window stays", w.state["files"] == before and "File name" in now, (w.state["files"], now[:1000], out))
            if "none" in said: c.act(a, ("click", "OK"))
            c.act(a, ("click", "Cancel"))
        print(f"OFF  the file window never lies over what the person is in. Needs the window order to hold for a window that a step opens: it comes in front, and after Open the browser stays there. Red in both jobs of run 52274702000. Put back with that change: all(fine for fine, _ in lay). Now: {[saw[1] for _, saw in lay][:1]}", flush=True)
    finally: shutil.rmtree(long, ignore_errors=True); click(*spot)
    return them
def person():
    """Another app of theirs, in front."""
    them = subprocess.Popen([sys.executable, str(HERE / "person.py")], stdout=subprocess.PIPE); return them, json.loads(them.stdout.readline())["value"]
def theirs_in_front(window, spot):
    """Clicks into their window, but only where nothing lies over it: Chrome stays in front after a file window (OFF, above), and a click that lands on it is one in Chrome."""
    for _ in range(10):
        u.SetWindowPos(t.HWND(window), None, 0, 0, 0, 0, 0x13); time.sleep(.1)
        if at(*spot) == window: break
    else: return False
    click(*spot); end = time.time() + 2
    while u.GetForegroundWindow() != window and time.time() < end: time.sleep(.01)
    return u.GetForegroundWindow() == window
def asked(start, w, a, check):
    """The same at Ask, for a person who is asked in a chat: word for word what they read, that a no sends nothing and a yes that file alone. Gives back a client at Full."""
    long = folder().resolve(); site = w.url.split("/")[2]; (long / "real").mkdir(); (long / "real" / "proof.txt").write_bytes(b"x")
    subprocess.run(["cmd", "/c", "mklink", "/J", str(long / "way"), str(long / "real")], check=True, stdout=subprocess.DEVNULL); sizes = iter(range(11, 99))
    ALWAYS, NOT_ALL = " “Always” is for all files right in that folder, on this website.", " The `upload` rule covers no file: that takes one for a folder and website."
    def may(*whats, only=None, agent="ag-1", upload="allow"):
        c.caller = {"agent": agent, "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": [{"id": "no", "what": "upload", "answer": "never"}] if upload == "never" else []}],
                    "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": only or "*", "answer": "allow"}, *({"id": what, "what": what, "answer": "allow"} for what in whats)]}
    def begin(): nonlocal c; os.environ["THIRDHAND_TRACE"] = "1"; c = start(chat=True); del os.environ["THIRDHAND_TRACE"]; may("unclear")
    def opens(*rules): may("unclear", *rules); c.says = "yes"; ok, out, _ = c.act(a, ("click", "Screenshots: No file chosen"), ("wait", "File name:")); ok or check("a file window opens for an agent at Ask", ok, (out, c.asked)); c.asked.clear()
    def does(says, step):
        """Whether it was done, what the agent heard, and each question. One longer than a chat takes is asked at the computer, and gets the same answer there."""
        c.says = says; c.asked.clear(); ANSWER.write_text(says); ok, out, _ = chooses(c, a, step[2]) if step[:2] == ("choose", "Screenshots: No file chosen") else c.act(a, step); there = ANSWER.read_text(encoding="utf8"); ANSWER.unlink()
        for where, q in [("in the chat", q) for q, _, _ in c.asked] + [("at the computer", there)] * (there != says): print(f"asked  {where}, {len(q)} characters, {'with' if 'It hands a file to a website.' in q else 'without'} the sentence on handing over, then {says}", flush=True)
        return ok, out.split("Window now")[0], [q for q, _, _ in c.asked] + [there] * (there != says)
    def new(name="proof.txt"): n = next(sizes); (long / name).write_bytes(b"x" * n); return str(long / name), [f"{name} {n}"]
    def got(want):
        end = time.time() + 3
        while w.state["files"] != want and time.time() < end: time.sleep(.05)
        return w.state["files"] == want
    def types(path): c.says = "yes"; ok, out, _ = c.act(a, ("type", "File name:", path)); ok or check("a path is typed at Ask", ok, (path, out, c.asked)); c.asked.clear()
    def one_that(says): return lambda read, _=None: len(read) == 1 and says in read[0]
    def refused(name, step, right):
        before = w.state["files"]; ok, told, read = does("no", step); time.sleep(.5); check(f"at Ask no file goes: {name}", not ok and right(read, told) and w.state["files"] == before, (w.state["files"], read, told)); return read or [told]
    c = them = None
    try:
        # What they did right before thirdhand began can have been in the browser, and counts for 10 s. What they do now is known to be in
        # their own app, though nobody has looked at the browser yet: the first question names the website all the same.
        begin(); them, window = person(); time.sleep(11); there = theirs_in_front(window, (500, 350)); shown = set(); check("the person is in their own app", there, (front_app(), at(500, 350), window)); c.look(a)
        for rules in ((), ("unclear",), ("unclear", "upload")):
            for name, step in (("Open", ("click", "Open")), ("Return", ("press", "return"))):
                one, want = new(); opens(); types(one); may(*rules); parts = f"Give the website the file “{one}” on {site}.", ALWAYS + (NOT_ALL if "upload" in rules else ""); for_ = f"{name}, allowed besides: {', '.join(rules) or 'nothing'}"
                shown.update(refused(for_, step, lambda read, _: len(read) == 1 and parts[0] in read[0] and read[0].endswith(parts[1]))); before = w.state["files"]; ok, told, read = does("yes", step)
                check(f"after a yes that file goes, and no other: {for_}", got(want) and before != want and len(read) == 1 and parts[0] in read[0], (before, w.state["files"], want, read, told))
        # The same in one step: the page's button, the path, and Open.
        one, want = new(); may("unclear"); fits = lambda read: len(read) == 1 and f"the file “{one}” on {site}." in read[0]
        refused("choose with a path", ("choose", "Screenshots: No file chosen", one), lambda read, _: fits(read)); before = w.state["files"]; ok, told, read = does("yes", ("choose", "Open", one))
        check("after a yes to choose with a path that file goes, and no other", ok and got(want) and before != want and fits(read), (before, w.state["files"], want, read, told))
        for question in sorted(shown): print(f"asked  {question}", flush=True)
        one, want = new(); opens(); types(one)
        for q in refused("Alt and O", ("press", "alt+o"), one_that("it can't be told which")): print(f"asked  {' '.join(q.split())[:600]}", flush=True)
        before = w.state["files"]; _, told, _ = does("yes", ("press", "alt+o")); went = got(want); check(f"after a yes to Alt and O {'that file goes' if went else 'nothing goes'}", went or w.state["files"] == before, (w.state["files"], want, told))
        if went: opens()
        for name, said, want in (("a folder that is a link", str(long / "way" / "proof.txt"), f"“{long / 'real' / 'proof.txt'}” on {site}"), ("a file that isn't there", str(long / "none.txt"), "it can't be told which"), ("a name without its folder", "proof.txt", "it can't be told which")):
            types(said); refused(name, ("click", "Open"), one_that(want))
        # A double click on its row hands a file over just as Open does. The folder's path brings its rows. Their names can be without an ending.
        holds = "".join(random.choices("abcdefgh", k=20)); (long / "rowfile.txt").write_text(holds); want = ["rowfile.txt 20"]; types(str(long)); does("yes", ("click", "Open")); row, end = None, time.time() + 6
        while not row and time.time() < end: row = re.search(r'row "(rowfile[^"]*)"', c.look(a)[1]); time.sleep(.1)
        check("the folder's rows are told", bool(row), c.look(a)[1][:1500])
        if row:
            right = lambda read, _=None: one_that(row[1])(read) and "it can't be told which" in read[0] and "search the web" not in read[0]
            print("asked ", *refused("a double click on its row", ("open", row[1]), right), flush=True); check("and the page read nothing of it", holds not in w.state["read"], w.state["read"])
            _, told, read = does("yes", ("open", row[1])); went, end = got(want), time.time() + 3
            while w.state["read"] != [holds] and time.time() < end: time.sleep(.05)
            check("after a yes to that the page has just that file, by what is in it", went and w.state["read"] == [holds] and right(read), (w.state["files"], w.state["read"], holds, told, read)); opens()
            # One click only selects it. By the press that selects a row some systems open its file, so that is asked about too.
            types(str(long)); does("yes", ("click", "Open")); told_of = lambda: next((l.strip() for l in c.look(a)[1].splitlines() if f'row "{row[1]}"' in l), ""); end = time.time() + 6
            while not told_of() and time.time() < end: time.sleep(.1)
            one_click = lambda read: one_that(f"lick “{row[1]}” in a list")(read) and "it can't be told which" in read[0]; chosen = lambda: " selected" in told_of(); before, was = (w.state["files"], w.state["read"]), told_of()
            ok, told, read = does("no", ("click", row[1])); time.sleep(.5); check("one click on its row is asked about once, and after a no it isn't selected and the page gets nothing", was and not chosen() and not ok and one_click(read) and (w.state["files"], w.state["read"]) == before, (was, told_of(), w.state["files"], before, read, told))
            if read: print(f"asked  {' '.join(read[0].split())}", flush=True)
            seen = len(TRACE.read_text(encoding="utf8", errors="replace")); ok, told, read = does("yes", ("click", row[1])); end = time.time() + 3
            while not chosen() and time.time() < end: time.sleep(.05)
            time.sleep(.5); there = c.look(a)[1]; check("after a yes it is selected, the window stays and the page gets nothing", chosen() and "File name:" in there and one_click(read) and (w.state["files"], w.state["read"]) == before, (told_of(), w.state["files"], before, read, told, there[:1000]))
            ways = re.findall(r"\b((?:Select|Invoke|Toggle|Default): .*)", TRACE.read_text(encoding="utf8", errors="replace")[seen:]); print(f"way    one click on a file's row: {ways or 'none was told'}", flush=True)
            c.act(a, ("click", "Cancel")); opens()
        types(one); may("unclear", upload="never"); refused("where files are never given", ("click", "Open"), lambda read, told: not read and "asked: " not in told)
        # Who may use this website alone is told the field and the two buttons, and of the field only their own words.
        may(only=site); ok, out, _ = c.look(a); field = [l for l in out.splitlines() if "File name:" in l]; lines = out.splitlines(); at_ = next((i for i, l in enumerate(lines) if l.strip().split(" ")[0] == "dialog"), 0)
        deep = lambda l: len(l) - len(l.lstrip()); more = itertools.takewhile(lambda l: deep(l) > deep(lines[at_]), lines[at_ + 1:]); inside = [lines[at_].strip()] + list(more)
        check("with one website it sees the field, Open and Cancel", ok and len(field) == 1 and one in field[0] and all(any(b in l for l in inside) for b in ('button "Open"', 'button "Cancel"')), out)
        other = [l for l in inside[1:] if "File name:" not in l and not any(b in l for b in ('button "Open"', 'button "Cancel"'))]; check("and nothing else of that window", inside[0] == "dialog" and not other and out.count("made-up-") == 1, out)
        may(only=site, agent="ag-2"); ok, out, _ = c.look(a); check("another agent sees that the field is there, and not what was typed", "File name:" in out and "proof" not in out and "made-up-" not in out, out)
        may(only="shop.example.org"); c.says = "no"; ok, out, _ = c.look(a); check("one with another website sees none of it", "File name:" not in out and "made-up-" not in out, out)
        # Who hasn't seen it come can't say for whom it is.
        begin(); c.look(a); types(one); refused("a window that was there before", ("click", "Open"), lambda read, _: one_that(one)(read) and "it can't be told which website asked" in read[0])
        ok, told, read = does("no", ("press", "escape")); check("Escape closes that window without a question", ok and not read and "asked: " not in told, (told, read)); return start(full=True)
    finally: (long / "way").rmdir(); shutil.rmtree(long, ignore_errors=True); them and them.kill()
