"""Whom thirdhand believes that it speaks for the person, with real processes: `docs/questions.md`, part 5, "On Windows".

  vouch.py [NAME...]     all rows, or these

For hosted machines alone: it puts programs where PurePoint and thirdhand are installed. `Standin.cs` stands in for PurePoint."""
import atexit, ctypes, hashlib, json, os, pathlib, queue, re, shutil, struct, subprocess, sys, tempfile, threading, time, traceback

if "GITHUB_ACTIONS" not in os.environ: sys.exit("only on a hosted machine: it writes where the person's programs are")
HERE = pathlib.Path(__file__).resolve().parent
BUILT = pathlib.Path(os.environ.get("BUILT", HERE / "build"))
HOME = pathlib.Path(os.environ["USERPROFILE"]); LOCAL = HOME / "AppData/Local"
THIRDHAND, ENGINE = LOCAL / "Programs/thirdhand/thirdhand.exe", LOCAL / "PurePoint/pu-engine.exe"; COPY = HOME / ".pu/bin/pu-engine.exe"
SID = re.search(r"S-1-5-[\d-]+", subprocess.run(["whoami", "/user"], capture_output=True, text=True).stdout)[0]
PIPE = f"thirdhand-{SID}"
def daemon(home):
    """PurePoint's name for the pipe of this home, written down here a second time."""
    place = str(pathlib.Path(os.path.realpath(home)) / ".pu" / "daemon.sock")
    return "purepoint-" + hashlib.sha256((place[0].upper() + place[1:]).encode()).hexdigest()[:16] + "-daemon"
MINE = daemon(HOME)
FOLDER = pathlib.Path(tempfile.mkdtemp()); OTHER = pathlib.Path(tempfile.mkdtemp()); (OTHER / "AppData/Local").mkdir(parents=True)
CAN = {"elicitation": {"form": {}}, "extensions": {"dev.purepoint/person-only": {}}}
APP = "contract-form"; LONG = 20
running, failed = [], []

def end(p):
    if p.poll() is None: p.kill()
    p.wait()
def ends_all():
    while running: end(running.pop())
atexit.register(ends_all)

def thirdhand(says="", fresh=True, env=None, exe=None, never=False, window=False):
    """Starts it anew, with what the person says when they are asked."""
    subprocess.run([THIRDHAND, "quit"], capture_output=True, timeout=30)
    ends_all()
    if fresh: subprocess.run(["reg", "delete", r"HKCU\Software\thirdhand", "/v", "test-vouching", "/f"], capture_output=True)
    for name in ("asked", "take-back", "give", "never", "window"): (FOLDER / name).unlink(missing_ok=True)
    (FOLDER / "says").write_text(says)
    if never: (FOLDER / "never").touch()
    if window: (FOLDER / "window").touch()
    for _ in range(100):
        # The one before may still be ending, and then this one gives way to it.
        p = subprocess.Popen([exe or THIRDHAND, "serve", FOLDER], env={**os.environ, **(env or {})}, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        end_of = time.time() + 5
        while time.time() < end_of and p.poll() is None:
            if PIPE in os.listdir("\\\\.\\pipe\\"): break
            time.sleep(.02)
        time.sleep(.1)
        if p.poll() is None: running.append(p); return p
    raise RuntimeError("thirdhand doesn't start")
def asked(): return (FOLDER / "asked").read_text("utf8").count("\n") if (FOLDER / "asked").exists() else 0

class Client:
    def __init__(self, *args, exe=ENGINE, level="full", before=None, greets=True):
        self.p = subprocess.Popen([exe, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(FOLDER / "errors", "ab")); running.append(self.p)
        self.level, self.n, self.lines, self.news = level, 0, queue.Queue(), []
        threading.Thread(target=self.reads, daemon=True).start()
        if before: time.sleep(.5); before(); self.p.stdin.write(b"\n"); self.p.stdin.flush()
        # The relay says this by itself.
        if greets: self.raw({"thirdhand": 1, "want": "mcp"}); got = self.lines.get(timeout=LONG); assert got == {"ok": True, "text": ""}, got
    def reads(self):
        for line in self.p.stdout: self.lines.put(json.loads(line))
        self.lines.put(None)
    def raw(self, m): self.p.stdin.write(json.dumps(m).encode() + b"\n"); self.p.stdin.flush()
    def post(self, tool, args, **more):
        self.n += 1
        caller = {"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": [], "layers": [{"who": "machine", "name": "studio", "level": self.level, "rules": []}]}
        meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientInfo": {"name": "PurePoint", "version": "0"}, "io.modelcontextprotocol/clientCapabilities": CAN, "dev.purepoint/caller": caller, "progressToken": self.n}
        self.raw({"jsonrpc": "2.0", "id": self.n, "method": "tools/call", "params": {"name": tool, "arguments": args, "_meta": meta, **more}})
        return self.n
    def answer(self, n, seconds=LONG):
        until = time.time() + seconds
        while True:
            m = self.lines.get(timeout=max(.01, until - time.time()))
            if m is None: return {"gone": True}
            if "method" in m: self.news.append(m["params"]["message"])
            elif m["id"] == n: return m["result"]
    def call(self, tool="look", args=None, **more): return self.answer(self.post(tool, args or {"app": APP}, **more))
    def yes(self, asked_it): return self.call(requestState=asked_it["requestState"], inputResponses={"allow": {"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.purepoint/answered-by": "person"}}})

def text(r): return r["content"][0]["text"] if "content" in r else json.dumps(r)
def fine(r): return r.get("isError") is False and APP in text(r)
def in_chat(r): return r.get("resultType") == "input_required"
def believed(c):
    """At Full nothing is asked, and at Ask it is asked in the chat."""
    c.level = "full"; full = c.call(); c.level = "ask"; ask = c.call()
    assert fine(full) == in_chat(ask), f"half believed: {text(full)[:300]} / {text(ask)[:300]}"
    return fine(full)
def not_believed(c, why):
    r = c.call(); says = " ".join(c.news)
    assert not fine(r) and not in_chat(r), f"BELIEVED: {text(r)[:300]}"
    assert why in says, f"the reason isn't {why!r}: {says!r} {text(r)[:300]}"
STRANGER = "can't tell that this program speaks for you"
JOIN = ("join", PIPE, MINE)

def the_right_one():
    """After one yes PurePoint's level counts and it asks in its chat; and still after thirdhand has started again."""
    thirdhand("yes"); c = Client(*JOIN)
    assert believed(c) and asked() == 1, asked()
    assert any("only once you have allowed that in thirdhand's own window" in n for n in c.news), c.news
    assert fine(c.yes(c.call())), "a yes in the chat"
    # That a press can be seen at all: another row goes by its not being there.
    (FOLDER / "form").unlink(missing_ok=True); c.level = "full"; r = c.call("act", {"app": APP, "steps": [{"do": "click", "target": "Go"}]}); assert "Go" in form(), text(r)[:300]
    thirdhand("", fresh=False); assert believed(Client(*JOIN)) and asked() == 0
def without_a_yes():
    thirdhand("no"); c = Client(*JOIN); not_believed(c, "only once you have allowed that"); end(c.p)
    # A no counts for the next connection too, which isn't asked about.
    not_believed(Client(*JOIN), "you didn't let PurePoint ask you in its chat"); assert asked() == 1, asked()
def a_second_one_with_a_home_of_its_own():
    thirdhand("yes"); own = Client(*JOIN); assert believed(own)
    not_believed(Client("join", PIPE, daemon(OTHER)), "isn't the one of your own account's folder")
    assert believed(own), "the person's own is still believed"
def a_second_one_and_no_first():
    thirdhand("yes"); not_believed(Client("join", PIPE, daemon(OTHER)), "doesn't run from your own account's folder"); assert asked() == 0
def a_program_that_lies_elsewhere():
    """Though it serves the person's PurePoint. With the right name it hears that it is the folder."""
    thirdhand("yes")
    for name, why in ("other.exe", STRANGER), ("pu-engine.exe", "isn't in the folder that its installer suggests"):
        copy = FOLDER / name; shutil.copy(ENGINE, copy); c = Client(*JOIN, exe=copy); not_believed(c, why); end(c.p)
    assert asked() == 0
def the_same_file_by_other_names():
    """In capitals, by its short name, and by way of a folder that leads there. thirdhand itself is started so too."""
    def ways(file):
        short = ctypes.create_unicode_buffer(600); ctypes.windll.kernel32.GetShortPathNameW(str(file), short, 600)
        link = OTHER / f"to-{file.stem}"
        if not link.exists(): subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(file.parent)], check=True, capture_output=True)
        if short.value.lower() == str(file).lower(): print("     no short names on this disk, so that isn't tried")
        return [str(file).upper(), short.value, str(link / file.name)]
    for its, engine in zip(ways(THIRDHAND), ways(ENGINE)):
        thirdhand("yes", exe=its); assert believed(Client(*JOIN, exe=engine)), (its, engine)
def somebody_else_has_the_name():
    """thirdhand says so, and doesn't run without its pipe or with another. A pipe that lets nobody in stands for another
    account's: a real second account wasn't tried."""
    subprocess.run([THIRDHAND, "quit"], capture_output=True, timeout=30); ends_all(); time.sleep(.3)
    p = subprocess.Popen([ENGINE, "take", PIPE], stderr=subprocess.PIPE); running.append(p); assert p.stderr.readline().strip() == b"taken"
    out = subprocess.run([THIRDHAND, "status"], capture_output=True, text=True, timeout=40)
    assert out.returncode == 1 and "has the name of thirdhand's pipe" in out.stderr, (out.returncode, out.stdout, out.stderr)
    left = subprocess.run(["tasklist", "/fi", "imagename eq thirdhand.exe", "/nh"], capture_output=True, text=True).stdout
    assert "thirdhand.exe" not in left, left
def the_relay():
    """What any agent can start: also with the right one there."""
    thirdhand("yes"); assert believed(Client(*JOIN)); not_believed(Client("mcp", exe=THIRDHAND, greets=False), STRANGER)
def who_comes_by_the_former_name():
    """0.3.2's, which this one still serves for agents that began before. Nobody is vouched for there."""
    thirdhand("yes"); c = Client(*JOIN); assert believed(c); end(c.p); ends = time.time() + 5; former = []
    while not former: former = [n for n in os.listdir("\\\\.\\pipe\\") if re.fullmatch(re.escape(PIPE) + "-[0-9a-f]{16}", n)]; assert time.time() < ends
    not_believed(Client("join", former[0], MINE), STRANGER)
def the_copy_that_pu_starts():
    """PurePoint's daemon can run from the person's `.pu` too."""
    thirdhand("yes"); COPY.parent.mkdir(exist_ok=True); shutil.copy(ENGINE, COPY); assert believed(Client(*JOIN, exe=COPY))
    not_believed(Client("join", PIPE, daemon(OTHER), exe=COPY), "isn't the one of your own account's folder")
def says_it_is(version, marked, at):
    """A copy with another version in its VS_FIXEDFILEINFO, and with the mark of what isn't a release."""
    whole = bytearray((BUILT / "standin.exe").read_bytes()); its = whole.index(struct.pack("<I", 0xFEEF04BD)); a, b, c = version or (99, 0, 0)
    assert struct.unpack_from("<HHHH", whole, its + 8) == (23, 0, 0, 0); struct.pack_into("<HHHH", whole, its + 8, b, a, 0, c); struct.pack_into("<II", whole, its + 24, 0x3F, 2 if marked else 0)
    if version is None: struct.pack_into("<H", whole, its - 38, 0)
    at.write_bytes(whole)
def refused_for_its_version(version, marked=False):
    """In either place it is the version of the program that joined."""
    thirdhand("yes"); says_it_is(version, marked, COPY); not_believed(Client(*JOIN, exe=COPY), "PurePoint 0.23.0 can"); ends_all()
    thirdhand("yes"); ENGINE.rename(ENGINE.with_name("new.exe"))
    try: says_it_is(version, marked, ENGINE); not_believed(Client(*JOIN), "PurePoint 0.23.0 can"); assert asked() == 0
    finally: ends_all(); time.sleep(.2); ENGINE.unlink(); ENGINE.with_name("new.exe").rename(ENGINE)
def one_just_too_old(): refused_for_its_version((0, 22, 65535))
def one_that_says_no_version(): refused_for_its_version(None)
def a_new_one_that_is_no_release():
    refused_for_its_version((99, 0, 0), marked=True)
    # The same without the mark is believed, so it is the mark that counts.
    thirdhand("yes"); says_it_is((99, 0, 0), False, COPY); assert believed(Client(*JOIN, exe=COPY))
def one_that_was_updated():
    """It is renamed while it runs, and the new file lies in its place, before it joins."""
    thirdhand("yes"); old = ENGINE.with_name("pu-engine.exe.old-1")
    def updated(): ENGINE.rename(old); shutil.copy(BUILT / "standin.exe", ENGINE)
    try: not_believed(Client(*JOIN, "late", before=updated), "Restart PurePoint"); assert asked() == 0
    finally: ends_all(); time.sleep(.2); ENGINE.unlink(); old.rename(ENGINE)
def an_older_purepoint():
    """The right program, serving the person's PurePoint, but it starts `thirdhand mcp` and never joins itself."""
    thirdhand("yes"); not_believed(Client("starts", str(THIRDHAND), MINE, greets=False), STRANGER); assert asked() == 0
def full_before_and_after_the_yes():
    """What the very same connection says of its level counts for nothing before."""
    thirdhand("no"); c = Client(*JOIN); not_believed(c, "only once you have allowed that"); take_back("give"); assert believed(c)
def never_ask_me_gives_no_yes():
    """It is on in thirdhand's own settings. The person is asked all the same, and a no stays one: nothing comes in the chat."""
    # Who refuses everything also asks where it needn't, so here the window is there. Nothing comes in it.
    thirdhand("no", never=True, window=True); c = Client(*JOIN, level="ask"); r = c.call(); assert asked() == 1 and not in_chat(r) and fine(r), (asked(), text(r)[:300])
    thirdhand("yes", never=True); assert believed(Client(*JOIN)) and asked() == 1, asked()
def a_connection_that_was_left_to_another():
    """The right program joins, leaves the connection to one of an agent's, and ends."""
    thirdhand("yes"); assert believed(Client(*JOIN)); copy = FOLDER / "theirs.exe"; shutil.copy(ENGINE, copy)
    not_believed(Client("hand", PIPE, str(copy)), STRANGER)
def thirdhand_with_another_home():
    """An agent starts thirdhand with a home of its own, and PurePoint there."""
    env = {"USERPROFILE": str(OTHER), "HOME": str(OTHER), "LOCALAPPDATA": str(OTHER / "AppData/Local")}
    thirdhand("yes", env=env); not_believed(Client("join", PIPE, daemon(OTHER)), "doesn't run from your own account's folder")
    assert believed(Client(*JOIN)), "the person's own is, whatever it was started with"
def while_its_pipe_is_busy():
    """It takes a second to say that nothing can be said, so the question has to stand in thirdhand's window that long."""
    (FOLDER / "form").unlink(missing_ok=True)
    thirdhand("yes", window=True); c = Client(*JOIN, "once"); c.post("act", {"app": APP, "steps": [{"do": "click", "target": "Go"}]})
    m = c.lines.get(timeout=LONG); assert m and "Windows doesn't say just now" in m.get("params", {}).get("message", ""), m
    time.sleep(1); assert asked() == 0 and c.lines.empty() and "Go" not in form(), form()
def nobody_answers():
    """The call waits, and does nothing before the end: the time that thirdhand gives them is cut short by their late no."""
    thirdhand(""); c = Client(*JOIN); n = c.post("look", {"app": APP}); time.sleep(1.5)
    assert asked() == 1 and c.lines.qsize() == 1, "only the news is there"
    (FOLDER / "says").write_text("no"); r = c.answer(n); assert not fine(r) and not in_chat(r), text(r)
def take_back(how="take-back"):
    (FOLDER / how).touch(); until = time.time() + 5
    while (FOLDER / how).exists(): assert time.time() < until; time.sleep(.01)
def taken_back_while_a_question_is_open():
    thirdhand("yes"); c = Client(*JOIN, level="ask"); q = c.call(); assert in_chat(q), text(q)
    take_back(); r = c.yes(q); assert not fine(r) and not in_chat(r), text(r)
    # The connection closes, so that PurePoint takes its card back. It may join again, as a stranger.
    try: assert c.lines.get(timeout=6) is None, "something came"
    except queue.Empty: raise AssertionError("the connection stays open") from None
    not_believed(Client(*JOIN), "you didn't let PurePoint"); assert asked() == 1
    # Nor is it back after a start.
    thirdhand("no", fresh=False); not_believed(Client(*JOIN), "only once you have allowed that"); assert asked() == 1
def taken_back_between_two_steps():
    thirdhand("yes"); c = Client(*JOIN); assert fine(c.call())
    n = c.post("act", {"app": APP, "steps": [{"do": "wait", "seconds": 4}, {"do": "wait", "seconds": 4}]}); time.sleep(1); began = time.time(); take_back()
    r = c.answer(n); assert r.get("isError") and time.time() - began < 3, f"{time.time() - began:.1f} s: {text(r)}"

def form(): return (FOLDER / "form").read_text("utf8") if (FOLDER / "form").exists() else ""
def errors(): return (FOLDER / "errors").read_text("utf8", "replace")[-1500:]

ROWS = [the_right_one, without_a_yes, a_second_one_with_a_home_of_its_own, a_second_one_and_no_first, a_program_that_lies_elsewhere, the_same_file_by_other_names, somebody_else_has_the_name, the_relay, who_comes_by_the_former_name, the_copy_that_pu_starts, one_just_too_old, one_that_says_no_version, a_new_one_that_is_no_release, one_that_was_updated, an_older_purepoint, full_before_and_after_the_yes, never_ask_me_gives_no_yes, a_connection_that_was_left_to_another, thirdhand_with_another_home, while_its_pipe_is_busy, nobody_answers, taken_back_while_a_question_is_open, taken_back_between_two_steps]

for at in (THIRDHAND, ENGINE, COPY):
    if at.exists(): sys.exit(f"there is a {at.name} already")
    at.parent.mkdir(parents=True, exist_ok=True)
(HOME / ".pu").mkdir(exist_ok=True)
shutil.copy(BUILT / "vouching.exe", THIRDHAND); shutil.copy(BUILT / "standin.exe", ENGINE)
app = subprocess.Popen([BUILT / "contract-form.exe", FOLDER / "form"])
try:
    for row in ROWS:
        if sys.argv[1:] and row.__name__ not in sys.argv[1:]: continue
        began = time.time(); (FOLDER / "errors").write_text("") if not running else None
        try: row(); print(f"ok   {row.__name__} ({time.time() - began:.1f} s)", flush=True)
        except Exception as e: failed.append(row.__name__); print(f"FAIL {row.__name__}: {type(e).__name__} {e}, line {[f.lineno for f in traceback.extract_tb(e.__traceback__)]}\n{errors()}", flush=True)
finally:
    # A relay that a stand-in started outlives it.
    subprocess.run([THIRDHAND, "quit"], capture_output=True); ends_all(); end(app); subprocess.run(["taskkill", "/f", "/im", "thirdhand.exe"], capture_output=True); time.sleep(1)
    for at in (THIRDHAND, ENGINE, COPY): at.unlink(missing_ok=True)
print(f"{len(failed)} failed" if failed else "all fine"); sys.exit(bool(failed))
