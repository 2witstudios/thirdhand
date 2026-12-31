"""One question for a page's button and the file it is pressed for, on real windows: the file goes that was asked about and no other, for a page that asked, and whatever stops it leaves
nothing behind that isn't told.

  together.py chrome|edge [ROUNDS] [DRIVE]     DRIVE: a folder on another kind of disk, whose files are told or have a question of their own"""
import ctypes, itertools, pathlib, re, shutil, subprocess, sys, tempfile, threading, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import here, clicks, files; from clicks import click, t, u
from here import Watch, front_app; from mcp import ANSWER, start, stop; from web import Web
if not here.CI: raise SystemExit("this takes the mouse. Run it in CI")
bad = []; edge = "edge" in sys.argv; rounds = next((int(a) for a in sys.argv[1:] if a.isdigit()), 2); drive = next((a for a in sys.argv[1:] if ":" in a), None); BUTTON, SPOT = "Screenshots: No file chosen", (500, 350)
NOTHING, SWAPPED, NOT_IT = "and this gave the website no file", "has changed since the person was asked", "doesn't show that file"
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1800]}"), flush=True); ok or bad.append(name)
def until(ready, seconds=3):
    end = time.time() + seconds
    while not (came := ready()) and time.time() < end: time.sleep(.02)
    return came
def called(h): text = ctypes.create_unicode_buffer(200); u.GetClassNameW(t.HWND(h), text, 200); return text.value
class Asked(list):
    """What was asked in the chat. `then` is done right as the person reads it, before their answer."""
    then = None
    def append(self, one):
        super().append(one); do, self.then = self.then, None
        if do: do()
def dialogs(): return [w[0] for w in clicks.over(None, w_.pid) if w[1] == "#32770"]
def field(h):
    """Its field for the name: the last window with this number, one inside the other."""
    found = []
    @clicks.EACH
    def each(w, _):
        if u.GetDlgCtrlID(t.HWND(w)) == 1148 and called(w) == "Edit": found.append(w)
        return True
    u.EnumChildWindows(t.HWND(h), each, 0); return found[0] if found else None
u.SendMessageW.argtypes = [t.HWND, t.UINT, t.WPARAM, ctypes.c_void_p]; u.SendMessageW.restype = ctypes.c_ssize_t
def holds(h): text = ctypes.create_unicode_buffer(600); u.SendMessageW(h, 13, 600, ctypes.cast(text, ctypes.c_void_p)); return text.value
def begins():
    """A thirdhand that asks in the chat, with nothing allowed but the browser and its websites."""
    c = start(chat=True); c.asked = Asked(); c.caller = {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}], "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}]}; return c
def new(folder, name="proof.txt"): n = next(sizes); (folder / name).write_bytes(b"x" * n); return str(folder / name), [f"{name} {n}"]
def away():
    """They are in their own app, in a new window of theirs, for longer than any touch of the browser counts."""
    global them, window
    them and them.kill(); them, window = files.person(); fine = files.theirs_in_front(window, SPOT); time.sleep(10.5); c.look(a); return fine
def does(says, path, then=None):
    """Whether it was done, what the agent heard, each question, whether the front stayed theirs, and whether the website got something."""
    was, c.says, c.asked.then = w_.state["files"], says, then; c.asked.clear(); ANSWER.write_text(says)
    with Watch() as seen: ok, out, _ = c.act(a, ("choose", BUTTON, path)); time.sleep(.7)
    there = ANSWER.read_text(encoding="utf8"); ANSWER.unlink(); return ok, out, [q for q, _, _ in c.asked] + [there] * (there != says), seen, w_.state["files"] != was
def one(read, path): return len(read) == 1 and "Screenshots" in read[0] and f"give the website the file “{path}”" in " ".join(read[0].split())
def tidy(name, seen, out):
    """After a failure with them in their own app: the window is really gone, the answer says so, and their window kept the front."""
    gone = until(lambda: not dialogs()); check(f"{name}: the window for files is really gone, and it is said so", gone and "The window for files is closed." in out, (dialogs(), out))
    print(f"FRONT {name}: {[n.split()[-1] == str(them.pid) for _, n in seen.moves]}, theirs in the end {front_app().endswith(f' {them.pid}')}", flush=True)
c = start(full=True); w_ = Web(**({"browser": "Microsoft/Edge/Application/msedge.exe"} if edge else {})); a = str(w_.pid); them = window = None; sizes = itertools.count(11)
long = files.folder().resolve(); (long / "real").mkdir(); subprocess.run(["cmd", "/c", "mklink", "/J", str(long / "way"), str(long / "real")], check=True, stdout=subprocess.DEVNULL)
try:
    c = begins(); got = lambda want: until(lambda: w_.state["files"] == want)
    theirs_in = []
    for k in range(rounds):
        path, want = new(long); fine = away(); ok, out, read, seen, _ = does("yes", path); check(f"{k} one question, and that file goes", fine and got(want) and one(read, path), (fine, w_.state["files"], want, read, out)); k or print(f"asked  {' '.join(' '.join(read).split())}", flush=True)
        real, want = new(long / "real"); path = str(long / "way" / "proof.txt"); fine = away(); ok, out, read, *_ = does("yes", path); check(f"{k} through a link: the question names where it leads, that file goes, and the agent hears only its own path", fine and got(want) and one(read, real) and real not in out, (fine, w_.state["files"], want, read, out))
        path, _ = new(long); fine = away(); asked = len(w_.asked); ok, out, read, seen, gave = does("no", path); check(f"{k} after a no nothing is pressed and no window comes", fine and one(read, path) and not ok and not gave and not dialogs() and "was pressed" not in out and path not in " ".join(out.split("\n")[1:]), (read, dialogs(), out))
        # Another file is put there while they read the question. Its size is what the website would tell.
        path, _ = new(long); fine = away(); swap = lambda: (new(long, "other.txt"), (long / "other.txt").replace(path)); ok, out, read, seen, gave = does("yes", path, swap); check(f"{k} another file in its place: nothing goes, and it is said why", fine and one(read, path) and not ok and not gave and SWAPPED in out and NOTHING in out, (read, w_.state["files"], out)); tidy(f"{k} another file in its place", seen, out)
        path, _ = new(long); fine = away(); ok, out, read, seen, gave = does("yes", path, lambda: pathlib.Path(path).unlink()); check(f"{k} the file is gone: nothing goes", fine and not ok and not gave and NOTHING in out, (read, w_.state["files"], out)); tidy(f"{k} the file is gone", seen, out)
        # They write another file's name over it, again and again from the moment ours shows. Whichever it finds, only the one that was asked about may go.
        path, want = new(long); other, theirs = new(long, "theirs.txt"); fine = away(); on, wrote = [True], []
        def person():
            while on:
                for h in dialogs():
                    edit = field(h)
                    if edit and holds(edit) == path: u.SendMessageW(edit, 12, 0, ctypes.cast(ctypes.create_unicode_buffer(other), ctypes.c_void_p)); wrote.append(time.time())
                time.sleep(.001)
        eyes = threading.Thread(target=person, daemon=True); eyes.start(); ok, out, read, seen, gave = does("yes", path); on.clear(); eyes.join()
        check(f"{k} they choose another file: theirs isn't given in the name of ours", fine and w_.state["files"] != theirs and (not gave or got(want)) and one(read, path), (w_.state["files"], theirs, out)); print(f"THEIRS {k}: written {len(wrote)} times; {'ours went' if gave else 'none went'}; the window is {'there' if dialogs() else 'gone'}; {' '.join(out.split())[:330]}", flush=True)
        theirs_in.append(bool(wrote)); check(f"{k} they choose another file: if nothing went, it is said that the window shows another", gave or not wrote or NOT_IT in out or SWAPPED in out, out)
        left = dialogs(); check(f"{k} they choose another file: what became of the window is said as it is", gave or ("is still open." in out) == bool(left) and ("is closed." in out) == (not left), (left, out))
        if left: c.says = "yes"; c.act(a, ("click", "Cancel")); until(lambda: not dialogs())
        # They are in the browser's other window as it fails: the window for files is left as it is.
        beside = clicks.Beside(w_); before = beside.windows(); path, _ = new(long); fine = away(); subprocess.run([here.ours[w_.profile].args[0], f"--user-data-dir={w_.profile}", "--new-window", "about:blank"], timeout=20); fresh = until(lambda: [h for h in beside.windows() if h not in before], 15); time.sleep(1)
        u.SetWindowPos(t.HWND(fresh[0]), t.HWND(-1), 300, 200, 600, 450, 0x40); u.SetWindowPos(t.HWND(fresh[0]), t.HWND(-2), 0, 0, 0, 0, 0x13); there = click(600, 520) == fresh[0]; swap = lambda: (new(long, "other.txt"), (long / "other.txt").replace(path)); ok, out, read, seen, gave = does("yes", path, swap); left = dialogs()
        check(f"{k} they are in the browser's other window: nothing goes, and the window is said to be there as it is", fine and there and not gave and not ok and ("is still open." in out) == bool(left) and ("is closed." in out) == (not left), (there, left, read, out)); print(f"BESIDE {k}: the window is {'there' if left else 'gone'}; {' '.join(out.split())[:330]}", flush=True)
        for h in left: u.PostMessageW(t.HWND(h), 0x10, None, None)
        u.PostMessageW(t.HWND(fresh[0]), 0x10, None, None); time.sleep(1)
    check("their file's name was really in the field in one round at least, or the row above shows nothing", any(theirs_in), theirs_in)
    # A file that can't be told beforehand: the button has its question and the file its own.
    path = str(long / "real" / "proof.txt"); new(long / "real"); far = "\\\\localhost\\" + path.replace(":", "$", 1)
    for name, path in [("a file of another computer's", far)] + ([("a file on that disk", new(pathlib.Path(tempfile.mkdtemp(dir=drive)))[0])] if drive else []):
        fine = away(); ok, out, read, seen, gave = does("yes", path); print(f"UNTOLD {name}: {len(read)} questions, {'the file went' if gave else 'nothing went'}; {[' '.join(q.split())[:200] for q in read]}; {' '.join(out.split())[:300]}", flush=True)
        if name.startswith("a file of another"): check(f"{name} isn't named before the button is pressed", fine and bool(read) and "give the website the file" not in read[0], (read, out))
        for h in dialogs(): u.PostMessageW(t.HWND(h), 0x10, None, None)
        time.sleep(1)
finally: (long / "way").rmdir(); shutil.rmtree(long, ignore_errors=True); them and them.kill(); w_.close(); stop()
print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
