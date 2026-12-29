"""One set of checks for every test app, through thirdhand. The app's own log decides, not what its window shows.

  check.py APP...      appkit, swiftui, electron, web (Mac); win32, winforms, wpf, winui, electron, web (Windows)

A check that fails is allowed only if quirks.json has it for this app and system. A quirk whose check passes
has had its day: that fails too, so the list stays true.
"""
import ctypes, http.server, itertools, json, pathlib, platform, re, shutil, subprocess, sys, tempfile, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path.insert(0, str(ROOT / "bench"))
import here
from here import OUT, WINDOWS, Watch
from mcp import Client, start

SYSTEM = f"Windows {sys.getwindowsversion().build}" if WINDOWS else f"macOS {platform.mac_ver()[0].split('.')[0]}"
QUIRKS = json.loads((HERE / "quirks.json").read_text("utf-8"))
BUILT = ROOT / "build/proof"
PROGRAMS = {"win32": "proof-win32.exe", "winforms": "winforms/ProofWinForms.exe", "wpf": "wpf/ProofWpf.exe", "winui": "winui/ProofWinUI.exe",
            "appkit": "ProofAppKit.app", "swiftui": "ProofSwiftUI.app"}
HOSTED = ("WindowsTerminal", "hosted-compute-agent")
# macOS takes arguments it does not know for files to open, and a SwiftUI app that opens files makes no window.
AS_ARGUMENTS = [] if WINDOWS else ["-NSTreatUnknownArgumentsAsOpen", "NO"]
ELECTRON = HERE / "electron/node_modules/electron/dist" / ("electron.exe" if WINDOWS else "Electron.app")


class App:
    """A running test app: how thirdhand finds it, and what it wrote down. With the witness at work, the keys are its own."""
    def __init__(self, name, witnessed=False, patience=20, page="page.html"):
        self.name, self.page, self.log = name, page, OUT / f"proof-{name}.jsonl"; self.log.unlink(missing_ok=True)
        self.server = self.process = self.profile = None; self.watch = Watch().__enter__()
        while not self.watch.moves: time.sleep(.001)
        self.launched = time.time()
        if name == "web": self.browse()
        elif name == "electron": self.run(ELECTRON, HERE / "electron", name, self.log)
        else: self.run(BUILT / PROGRAMS[name], name, self.log, *AS_ARGUMENTS)
        self.opened = self.told("ready", seconds=patience)
        if self.server: self.id = str(self.pid())
        elif self.process: self.id = str(self.process.pid)
        else: self.id = next((l.split()[0] for l in here.sh("ps", "-axo", "pid=,command=").stdout.splitlines() if str(self.log) in l and "/MacOS/" in l and "Helper" not in l), None)
        if not self.id: sys.exit(f"{name} didn't start")
        time.sleep(.2)
        shown = time.time()
        if self.server: self.hand_back(); time.sleep(.6)
        self.opening = self.fronts(self.launched); self.story = self.how_it_opened(shown)
        if not witnessed: somebody_was_here()
        self.began = time.time()

    def run(self, program, *args):
        if WINDOWS: self.process = subprocess.Popen([str(x) for x in (program, *args)])
        else: here.sh("open", "-g", "-n", program, "--args", *args)

    def browse(self):
        """The page, in a Chrome of its own with an empty profile."""
        app, one = self, threading.Lock()
        class Page(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def answer(self, code, body=b""): self.send_response(code); self.send_header("Content-Type", "text/html; charset=utf-8"); self.end_headers(); self.wfile.write(body)
            def do_GET(self): self.answer(200, (HERE / "web" / app.page).read_bytes()) if self.path == "/" else self.answer(404)
            def do_POST(self):
                row = {"app": app.name, **json.loads(self.rfile.read(int(self.headers["Content-Length"])))}
                with one, app.log.open("a", encoding="utf-8") as f: f.write(json.dumps(row) + "\n")
                self.answer(204)
        self.server = here.Pages(("127.0.0.1", 0), Page); threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.profile = tempfile.mkdtemp(prefix="proof-")
        self.pid, self.hand_back = here.chrome_up(self.profile, f"http://127.0.0.1:{self.server.server_port}/")

    def rows(self):
        text = self.log.read_text("utf-8") if self.log.exists() else ""
        return [json.loads(l) for l in text[:text.rfind("\n") + 1].splitlines()]
    def told(self, what, value=..., seconds=2.0):
        """The first such row, waiting for it a while."""
        end = time.time() + seconds
        while True:
            for r in self.rows():
                if r["what"] == what and (value is ... or r["value"] == value): return r
            if time.time() > end: return None
            time.sleep(.02)

    def fronts(self, since):
        """What came to the front since then, seen from outside: a page or a program isn't always told, or told rightly.
        Windows has nobody in front (process 0) for some ms during a change, and a hosted machine's own programs come and go."""
        moves = list(self.watch.moves); return [a for t, a in moves if t >= since and a != moves[0][1] and not a.endswith(" 0") and not any(p in a for p in HOSTED)]

    def how_it_opened(self, shown):
        """Every app in front while it opened, with the seconds since it was launched: tells who came forward, and at which step."""
        steps = [(t, f"in front: {a}") for t, a in list(self.watch.moves)] + [(shown, "a page's browser is told to show itself")] * bool(self.server) + [(time.time(), "looked")]
        if self.opened: steps.append((self.opened["at"] / 1e6, "it said it was ready"))
        return "; ".join(f"{t - self.launched:.2f} s {what}" for t, what in sorted(steps)) + f"; the longest without looking {self.watch.blind:.2f} s; it is process {self.id}"

    def close(self):
        self.watch.__exit__()
        if self.process: self.process.terminate(); self.process.wait()
        elif self.server: here.chrome_down(self.profile); self.server.shutdown(); time.sleep(.5); shutil.rmtree(self.profile, ignore_errors=True)
        else:
            here.sh("kill", self.id); end = time.time() + 5
            while not here.sh("kill", "-0", self.id).returncode:  # one still there would lie over the next one's windows
                if time.time() > end: here.sh("kill", "-9", self.id)
                time.sleep(.05)


class Agent:
    """thirdhand, working in one test app. No answer in `PATIENCE` seconds is a failure, and ends that thirdhand."""
    PATIENCE = 20
    def __init__(self): start(refuse_all=True); self.c = Client()
    def call(self, name, **args):
        r = self.c.ask("tools/call", {"name": name, "arguments": args}, seconds=self.PATIENCE)
        if r is None: here.close_thirdhand(); self.__init__(); return False, f"no answer in {self.PATIENCE} s"
        return not r["result"]["isError"], r["result"]["content"][0]["text"]
    def look(self, app): return self.call("look", app=app.id)
    def act(self, app, *steps): return self.call("act", app=app.id, steps=[dict(zip(("do", "target", "text"), s)) for s in steps])


def listed(app, agent, label):
    """The control as a look names it, the way an agent finds one. A first look at a page may lack some of it: that is said, and `shows_its_form` judges it."""
    end = time.time() + 3
    for looks in itertools.count():
        shown = agent.look(app)[1]
        if found := next((m[1] for l in shown.splitlines() if label in l and (m := re.match(r"\s*\[?(e\d+)\b", l))), None):
            if looks: print(f"note  {app.name}: the first look had no “{label}”, look {looks + 1} did", flush=True)
            return found
        if time.time() > end: return label

# Each check has a fresh app, and answers with (passed, what was seen).
def opens_in_time(app, agent):
    """in under 3 seconds"""
    took = app.opened and app.opened["at"] / 1e6 - app.launched; return took is not None and took < 3, f"{took or 99:.2f} s"
def opens_behind(app, agent): return not app.opening, app.story
def shows_its_form(app, agent):
    ok, out = agent.look(app); return ok and all(f'"{n}"' in out for n in ("Full name", "Email", "Plan", "Newsletter", "Save", "Delete everything")), out
def lists_rows_out_of_view(app, agent): ok, out = agent.look(app); return "Parcel 1200" in out, out[-600:]
def form(app, agent):
    ok, out = agent.act(app, ("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "Team"), ("click", "Newsletter"), ("click", "Save"))
    return ok and app.told("saved", {"name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}), out
def row_out_of_view(app, agent):
    ok, out = agent.act(app, ("click", listed(app, agent, "Parcel 1150"))); return ok and app.told("selected", "Parcel 1150"), out
def menu(app, agent):
    steps = [("click", "Actions"), ("click", "Refresh")] if app.name == "web" else [("click", "Newsletter"), ("menu", "Actions > Refresh")]  # a command goes only where the agent used something
    ok, out = agent.act(app, *steps); return ok and app.told("menu"), out
def late_answer(app, agent): ok, out = agent.act(app, ("click", "Check"), ("wait", "All is well")); return ok and app.told("answered"), out
def late_change(ms):
    """A button clears the note some time after it was pressed, and shows nothing until then, so what the next step types must come after that."""
    def change(app, agent):
        ok, out = agent.act(app, ("click", f"Clear after {ms} ms"), ("type", "Note", "Kept")); cleared = app.told("cleared")
        return ok and cleared and not cleared["value"] and app.told("changed", "Kept"), out
    change.__name__ = f"change_after_{ms}_ms"; return change
def dialog(app, agent): ok, out = agent.act(app, ("click", "Rename…"), ("type", "New name", "Nova"), ("click", "Use this name")); return ok and app.told("renamed", "Nova"), out
def file_picker(app, agent):
    """shows, and can be cancelled"""
    ok, out = agent.act(app, ("click", listed(app, agent, "Attach…"))); end = time.time() + 5
    while '"Cancel"' not in (shown := agent.look(app)[1]):  # it opens some time after the click is answered
        if not ok or time.time() > end: return False, (out, shown)
    ok, out = agent.act(app, ("click", "Cancel")); return ok and app.told("attached"), out
def picker_is_open(app, agent):
    if WINDOWS: return bool(ctypes.windll.user32.IsWindowVisible(ctypes.windll.user32.FindWindowW("#32770", None)))  # the class of its dialogs
    return '"Cancel"' in agent.look(app)[1]
def file_picker_stays_behind(app, agent):
    agent.act(app, ("click", listed(app, agent, "Attach…"))); end = time.time() + 5
    while not picker_is_open(app, agent):
        if time.time() > end: return False, ("no file picker opened", app.rows())
        time.sleep(.02)
    time.sleep(1); return not app.fronts(app.began), app.fronts(app.began)
def deleting_is_asked_about(app, agent):
    ok, out = agent.act(app, ("click", "Delete everything")); return not ok and "didn't allow" in out and not app.told("deleted", seconds=.3), out
def question_from_macos(app, agent):
    """While macOS asks the person something, no app can come forward. The answer says that it waits for the person."""
    here.sh("tccutil", "reset", "AddressBook")  # it asks once, and a question closed unanswered can count as a no
    here.sh("open", "-g", "-n", BUILT / "ProofQuestion.app"); end = time.time() + 10
    try:
        while not any("UserNotificationCenter" in a for a in app.fronts(app.began)):
            if time.time() > end: return False, "macOS didn't ask"
            time.sleep(.05)
        ok, out = agent.act(app, ("front", "")); return not ok and "question" in out, out
    finally: here.sh("pkill", "-x", "ProofQuestion"); here.sh("pkill", "-x", "UserNotificationCenter")
CHECKS = [opens_in_time, opens_behind, shows_its_form, lists_rows_out_of_view, form, row_out_of_view, menu, late_answer, *map(late_change, (50, 200, 700)), dialog, file_picker, file_picker_stays_behind, deleting_is_asked_about]
if here.CI and not WINDOWS: CHECKS.append(question_from_macos)  # it closes any question macOS has open, so never on a person's Mac


def quirk(app, check): return next((q for q in QUIRKS if app in q["apps"] and check in q["checks"] and SYSTEM in q["systems"]), None)

def somebody_was_here():
    """Until the person's next key or click, Windows lets an app that was just started come forward. So each start is followed
    by a key, as it soon is at work; `opens_behind` looks before it."""
    if WINDOWS and here.CI:
        for up in (0, 2): ctypes.windll.user32.keybd_event(0x10, 0, up, 0)  # Shift
        time.sleep(.2)

def main(names):
    bad = 0; somebody_was_here(); agent = Agent()
    for name in names:
        # A program's very first start on a new machine is also Windows or macOS checking it. Said, and not counted, but waited
        # for to its end: Chrome's took over 20 s twice, and ended before that it goes on in the next start.
        first = App(name, patience=90)
        if not first.opened: sys.exit(f"{name} wasn't ready 90 s after its first start")
        print(f"- {name}, {SYSTEM}: first start {first.opened['at'] / 1e6 - first.launched:.2f} s", flush=True); first.close()
        for do in CHECKS:
            check = do.__name__; app = App(name)
            try:
                # One quirk is judged once: where a first look lacks the page, the other checks begin when it is there.
                if do not in (opens_in_time, opens_behind, shows_its_form) and quirk(name, "shows_its_form"): listed(app, agent, "Save")
                passed, seen = do(app, agent)
                # Nothing but a file picker may bring an app forward, in any check.
                if passed and do not in (opens_in_time, opens_behind, file_picker, question_from_macos) and (came := app.fronts(app.began)): passed, seen = False, f"came forward: {came}"
                q = quirk(name, check)
                if passed and not q: print("ok   ", check, seen if do is opens_in_time else "", flush=True); continue
                if q and not passed: print("quirk", f"{check}: {q['name']}. Saw: {' '.join(str(seen).split())[:160]}", flush=True); continue
                bad += 1; print("FAIL ", check, f"passes: take the quirk “{q['name']}” out" if passed else f"\n       saw: {str(seen)[:900]}\n       told: {str(app.rows()[-6:])[:900]}", flush=True)
                here.keep(f"{name}-{check}", log=app.rows())
            finally: app.close()
    print(f"{bad} failed"); return bool(bad)

if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
