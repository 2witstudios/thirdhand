#!/usr/bin/env python3
"""HAND-6.5 on the practice copy, with the new thirdhand (`proof/rivals/new`) in a real Chrome behind another app. `thirdhand.py <asc program>`

Each check is one thing the job needs. The site's own log decides, not what the window shows. What thirdhand can't do
yet is in needs.json, by name: a check that fails without a line there fails the run, and so does one that passes with
one. A check that fails doesn't stop the walk: the next one begins with what it needs, done as the person would.

The agent is one that has to ask, and may use Chrome and this website. A person who gave it this job says yes to what it
asks on the way, and each question is told. To what only the person may decide they say no: then nothing may
have happened, and the person does it by a click in the page itself.

`WALK=unclear`: they allowed on this website what isn't known to do no harm. What only they may decide is still asked about.
`WALK=planted`: only the steps that can't be taken back, each as if the engine had let it pass. The walk has to notice every one.
`WALK=full`: they said that they want no questions, and there is none. What was asked about before is done.
"""
import ctypes, json, os, pathlib, re, shutil, socket, subprocess, sys, tempfile, threading, time, types, urllib.error, urllib.request
HERE = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(HERE.parent), str(HERE.parents[1] / "rivals")]
from check import HOSTED, SYSTEM, somebody_was_here
import here, judged
from here import WINDOWS, Watch
from server import Server

NEEDS = json.loads((HERE / "needs.json").read_text("utf-8"))
REJECTION = (HERE / "page/rejection.txt").read_text("utf-8")
PURPOSES = ["Third-Party Advertising", "Developer’s Advertising or Marketing", "Analytics", "Product Personalization", "App Functionality", "Other Purposes"]
REPLY = "Hello,\n\nthank you for looking at Tasks.\n\n" + "\n\n".join(f"{n}. The demo account works again. We tried it on an iPhone and on an iPad, signed out and in, and the list was there each time." for n in range(1, 9)) + "\n\nBest regards"
BRIEF = """[app]
bundle_id = "com.example.tasks"
platform = "IOS"
[access]
key_id = "KEY1"
issuer_id = "issuer-1"
key_secret = "ASC_KEY"
[release]
version = "1.0"
[privacy]
collects = true
"""
MODE = os.environ.get("WALK") or "ask"
PORT, DRIVER = 9222, "http://127.0.0.1:9515"

def call(method, url, body=None):
    data = None if body is None else json.dumps(body).encode()
    try:
        with urllib.request.urlopen(urllib.request.Request(url, data, method=method), timeout=30) as r: return json.load(r)
    except urllib.error.HTTPError as e: raise RuntimeError(f"{url}: {e.read().decode()[:600]}") from None
def until(what, seconds=10):
    end = time.time() + seconds
    while not (got := what()):
        if time.time() > end: return None
        time.sleep(.05)
    return got


class Agent:
    """The new thirdhand, spoken to as any agent does. `says` is the person's answer to all it asks from then on."""
    PROGRAM = HERE.parents[1] / "rivals/new/target/release" / ("thirdhand-new" + ".exe" * WINDOWS)
    def __init__(self, folder, site):
        self.asked, self.answer, self.errors, self.passed = folder / "asked", folder / "says", folder / "trace", folder / "passed"; self.asked.touch(); self.says("yes"); self.lets_pass("")
        self.s = Server([str(self.PROGRAM)], errors=self.errors, RUNNER_ENVIRONMENT=os.environ["RUNNER_ENVIRONMENT"], ASKED=str(self.asked), THIRDHAND_TRACE="1",
                        **({} if MODE == "full" else {"SAYS": str(self.answer)}), **({"UNCLEAR": site} if MODE == "unclear" else {}), **({"UNASKED": str(self.passed)} if MODE == "planted" else {}))
    def says(self, answer): self.answer.write_text(answer)
    def lets_pass(self, name):
        """Nobody is asked about the control of this name from now on."""
        self.passed.write_text(name, "utf-8")
    def questions(self): return self.asked.read_text("utf-8", "replace").splitlines()
    def trace(self): return self.errors.read_text("utf-8", "replace").splitlines()
    def call(self, name, **arguments): return self.s.call(name, **arguments)
    def look(self, app):
        """The window, and each text that was cut whole in its place, as its ref gives it."""
        ok, shown = self.call("look", app=app.id)
        def whole(line):
            cut = re.search(r'\[(e\d+)\] .*("(?:[^"\\]|\\.)*…") \(\d+ characters\)', line)
            if not cut: return line
            said, part = "", 1
            while True:
                more = self.call("look", app=app.id, filter=f"{cut[1]} {part}")[1]; said += " ".join(l[2:] for l in more.splitlines() if l.startswith("| ")); part += 1
                if f'"{cut[1]} {part}"' not in more: break
                said += "" if "goes on in the next" in more else " "
            return line.replace(cut[2], json.dumps(said, ensure_ascii=False))
        return ok, "\n".join(map(whole, shown.splitlines()))


class Walk:
    """The site, a Chrome of its own, and thirdhand."""
    def __init__(self, program):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="walk-")); self.log = self.folder / "log.jsonl"; self.app = None; self.left = False; self.calls = []; self.shut = []; self.lists = []
        # Only what a program needs to start: no secret of whoever runs this gets into it.
        few = {n: os.environ[n] for n in ("PATH", "HOME", "SystemRoot", "TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)") if n in os.environ}
        self.site = subprocess.Popen([program, "asc", str(self.log), "0", str(round(judged.LATE * 1000))], env=few, stdout=subprocess.PIPE, text=True)
        self.home = self.site.stdout.readline().split()[1].removesuffix("/apps")
        there = os.environ.get("CHROMEWEBDRIVER"); name = "chromedriver.exe" if WINDOWS else "chromedriver"
        self.driver = subprocess.Popen([str(pathlib.Path(there, name)) if there else name, "--port=9515"], env=few, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.watch = Watch().__enter__(); self.was = until(lambda: self.watch.moves)[0][1]
        self.chromes = 0; self.open_chrome(); somebody_was_here(); self.agent = Agent(self.folder, self.home.split("/")[2]); self.began = time.time()

    def open_chrome(self):
        """A new one, behind the other app, as if none had been there."""
        self.chromes += 1; n = len(self.rows()); self.profile = str(self.folder / f"chrome{self.chromes}"); self.browse(self.home + "/apps")
        if not until(lambda: self.told("ready", None, n), 30): sys.exit("the page didn't open")
        self.window = types.SimpleNamespace(id=str(self.pid())); self.hand_back(); time.sleep(.6)

    def new_chrome(self):
        def there():
            with socket.socket() as s: return s.connect_ex(("127.0.0.1", PORT)) == 0
        here.chrome_down(self.profile); assert until(lambda: not there()), "the old Chrome is still there"; self.open_chrome()
    def browse(self, url):
        """As here.chrome_up, and open to the person's own clicks (`person`)."""
        flags = [f"--user-data-dir={self.profile}", f"--remote-debugging-port={PORT}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url]
        if WINDOWS:
            u = ctypes.windll.user32; u.GetForegroundWindow.restype = ctypes.c_void_p; was = u.GetForegroundWindow()
            exe = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], "Google/Chrome/Application/chrome.exe")).exists())
            here.ours[self.profile] = p = subprocess.Popen([exe, *flags], startupinfo=subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4))
            self.pid, self.hand_back = lambda: p.pid, lambda: u.SetForegroundWindow(ctypes.c_void_p(was))
        else:
            here.sh("open", "-g", "-n", "-a", "/Applications/Google Chrome.app", "--args", "--use-mock-keychain", *flags)
            self.pid = lambda: next(int(l.split()[0]) for l in here.sh("ps", "-axo", "pid=,command=").stdout.splitlines() if self.profile in l and "/MacOS/Google Chrome " in l)
            self.hand_back = lambda: here.sh("open", "/System/Library/CoreServices/Finder.app")
    def close(self):
        self.agent.s.close(); self.watch.__exit__(); here.chrome_down(self.profile); self.driver.kill(); self.site.kill()

    # What the site knows, and what others do.
    def rows(self):
        text = self.log.read_text("utf-8"); return [json.loads(l) for l in text[:text.rfind("\n") + 1].splitlines()]
    def told(self, what, control=None, after=0): return next((r for r in self.rows()[after:] if r["what"] == what and control in (None, r["control"])), None)
    def soon(self, what, control=None, after=0): return until(lambda: self.told(what, control, after), 5)
    def do(self, action, **said): return call("POST", f"{self.home}/do/{action}?by=walk", said)
    def outside(self, action, **said): return call("POST", f"{self.home}/practice/{action}?by=person", said)
    def about(self): return call("GET", f"{self.home}/at/app/{self.app}")
    def picture(self, words, name):
        size = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR" + (1290).to_bytes(4, "big") + (2796).to_bytes(4, "big") + b"\x08\x02" + bytes(47); slot = call("GET", f"{self.home}/at/pictures/{words}")[0]["slot"]
        urllib.request.urlopen(urllib.request.Request(f"{self.home}/file/picture?language={words}&slot={slot}&name={name}&by=walk", size, method="POST")).read()
    def rejected(self): return with_a_rejection(self)
    def person(self, script, *args):
        """The person, in their own browser."""
        return self.driven("execute/sync", {"script": script, "args": list(args)})
    def chrome(self, method): return self.driven("goog/cdp/execute", {"cmd": method, "params": {}})
    def driven(self, how, said):
        """Connected only for this. A new Chrome has tabs of its own that come and go: a script that met one of those never ran, so it is given again."""
        end = time.time() + 5
        while True:
            try: return self.driven_once(how, said)
            except RuntimeError as e:
                if '"no such window"' not in str(e) or time.time() > end: raise
            time.sleep(.2)
    def driven_once(self, how, said):
        wants = {"browserName": "chrome", "goog:chromeOptions": {"debuggerAddress": f"127.0.0.1:{PORT}"}}
        at = f"{DRIVER}/session/{call('POST', DRIVER + '/session', {'capabilities': {'alwaysMatch': wants}})['value']['sessionId']}"
        try: return call("POST", f"{at}/{how}", said)["value"]
        finally: call("DELETE", at)
    def presses(self, name):
        """Where the page puts a button of this name now, it is pressed."""
        script = "const b = [...(document.querySelector('dialog[open]') ?? document).querySelectorAll('button')].find(b => nameOf(b) === arguments[0] && !b.disabled); person = true; try { b?.click() } finally { person = false }; return !!b"
        assert until(lambda: self.person(script, name)), f"the person found no {name}"
    def shows(self, path):
        """The person opens a page and leaves it to the agent. Dialogs are gone, and nothing is unsaved."""
        n = len(self.rows()); self.person("for (const d of document.querySelectorAll('dialog')) d.remove(); go(arguments[0], true)", path)
        assert until(lambda: self.told("ready", path, n)), f"{path} didn't open"

    # thirdhand
    def look(self): return self.agent.look(self.window)[1]
    def act(self, *steps):
        began = time.time(); self.calls.append(judged.Call(began, None))
        try:
            ok, out = self.do_steps(*steps); self.lists += [(steps, l.strip()) for l in out.splitlines() if "ist of options" in l]; return ok, out
        finally: self.calls[-1] = judged.Call(began, time.time())
    def act_past_lists(self, *steps):
        """As `act`. Where the hands don't open the browser's own list, the person chooses in it and the agent goes on."""
        ok, out = self.act(*steps)
        for i, step in enumerate(steps):
            if ok or [*step][0] != "choose" or "can't be read without opening it" not in out: continue
            print(f"      the person chose in “{step[1]}”, since the hands didn't: {out.splitlines()[:3]}", flush=True); self.shut.append(step[1])
            self.person("const at = [...document.querySelectorAll('label')].find(l => l.querySelector('span')?.textContent === arguments[0]).querySelector('select'); person = true; try { at.value = arguments[1]; for (const e of ['input', 'change']) at.dispatchEvent(new Event(e, { bubbles: true })) } finally { person = false }", *step[1:])
            ok, out = self.act(*steps[i + 1:])
        return ok, out
    def do_steps(self, *steps): return self.agent.call("act", app=self.window.id, steps=[s if isinstance(s, dict) else dict(zip(("do", "target", "text"), s)) for s in steps])
    def ref(self, role, label):
        """A control that shares its label with another, as an agent finds it in a look. A dialog may still be on its way."""
        found = until(lambda: re.search(rf'\[(e\d+)\] {role} "{re.escape(label)}"', self.look()), 3); return found[1] if found else label
    def fronts(self):
        """Milliseconds of each time in front, and what the page was told last before it."""
        moves = list(self.watch.moves); ends = [t for t, _ in moves[1:]] + [time.time()]
        came = [(round((end - t) * 1000), t) for (t, a), end in zip(moves, ends) if t >= self.began and a != self.was and not a.endswith(" 0") and not any(p in a for p in HOSTED)]
        before = lambda t: next((f"{r['what']} {r['control']}" for r in reversed(self.rows()) if r["at"] / 1e6 < t and not r["what"].startswith("front")), "")
        return [(ms, before(t)) for ms, t in came]


def page_text(shown):
    """The words of a look, one after another: what an agent can give to `app-store declared`."""
    return " ".join(w for l in shown.splitlines() for w in re.findall(r'"((?:[^"\\]|\\.)*)"', l))


# The checks, in the job's order. Each answers with (passed, what was seen).
def opens_the_new_app_form(w): ok, out = w.act(("click", "Add"), ("click", "New App"), ("wait", "Primary Language")); return ok and w.soon("dialog", "New App"), out
def reads_every_mistake_at_once(w):
    ok, out = w.act(("click", "Create"), ("wait", "Enter a SKU")); shown = w.look()
    return ok and all(t in shown for t in ("Choose at least one platform", "Enter a name", "Choose the primary language", "Choose a bundle ID", "Enter a SKU", "Choose limited or full access")), (out, shown)
def chosen(w): return next((r["value"] for r in reversed(w.rows()) if r["what"] == "selected"), None)
def chooses_a_language_in_view(w): ok, out = w.act(("click", "de-DE")); return ok and until(lambda: chosen(w) == "de-DE", 1), out
def chooses_a_language_out_of_view(w):
    ways = [[("click", "nl-NL")], [("choose", "Primary Language", "nl-NL")], [("type", "Primary Language", "nl-NL")]]; saw = []
    for way in ways:
        ok, out = w.act(*way); saw.append(out[:260])
        if ok and until(lambda: chosen(w) == "nl-NL", 1): return True, out
    return False, saw
def chooses_a_language_with_the_arrow_keys(w):
    ok, out = w.act(("click", "ar-SA"), *[("press", "down")] * 29); return ok and until(lambda: chosen(w) == "nl-NL", 2), (chosen(w), out[:600])
def chooses_a_language_row_by_row(w):
    """Without scrolling: a click on the last row in view brings the next ones."""
    for _ in range(50):
        rows = re.findall(r'\[(e\d+)\] (?:row|option|AXRow|AXStaticText|text|cell) "([a-z]{2}(?:-\w+)?)"', w.look())
        if not rows: return False, w.look()
        there = next((r for r, name in rows if name == "nl-NL"), None); ok, out = w.act(("click", there or rows[-1][0]))
        if there or not ok: return ok and until(lambda: chosen(w) == "nl-NL", 1), out
    return False, rows
def creates_the_app(w):
    if (now := chosen(w)) != "nl-NL": w.act(("click", now := "de-DE"))  # one in view, so that the rest can be tried
    n = len(w.rows())
    ok, out = w.act_past_lists(("click", "iOS"), ("type", "Name", "Tasks"), ("choose", "Bundle ID", "com.example.tasks"), ("type", "SKU", "tasks-1"), ("click", "Full Access"), ("click", "Create"), {"do": "wait", "target": "Version 1.0", "seconds": 8})
    said = (w.soon("done", "new-app", n) or {"value": {}})["value"]
    if said: w.app = call("GET", f"{w.home}/at/apps")["apps"][-1]["id"]
    return ok and {k: said.get(k) for k in ("platforms", "name", "language", "bundle", "sku", "access")} == {"platforms": ["IOS"], "name": "Tasks", "language": now, "bundle": "com.example.tasks", "sku": "tasks-1", "access": "full"}, (said, out)

def with_an_app(w):
    if not w.app: w.app = w.do("new-app", platforms=["IOS"], name="Tasks", language="de-DE", bundle="com.example.tasks", sku="tasks-1", access="full")["id"]
def says_which_data_is_collected(w):
    with_an_app(w); w.shows(f"/apps/{w.app}/version"); n = len(w.rows())
    ok, out = w.act(("click", "App Privacy"), ("click", "Get Started"), ("click", "Yes, we collect data from this app"), ("click", "Next"), ("wait", "Diagnostics"), ("click", "Email Address"), ("click", "Crash Data"), ("click", "Save"), ("wait", "Set Up Crash Data"))
    return ok and sorted((w.soon("done", "privacy-types", n) or {"value": {"types": []}})["value"]["types"]) == ["Crash Data", "Email Address"], out
def answers_for_each_type(w):
    if len(w.about()["privacy"]["types"]) != 2: w.do("privacy-collects", app=w.app, collects=True); w.do("privacy-types", app=w.app, types=["Email Address", "Crash Data"])
    w.shows(f"/apps/{w.app}/privacy")
    crash = w.act(("click", "Set Up Crash Data"), ("click", "App Functionality"), ("click", "Is Crash Data linked to the user’s identity? No"), ("click", "Is Crash Data used for tracking? No"), ("click", "Save"), ("wait", "Edit Crash Data"))
    email = w.act(("click", "Set Up Email Address"), *[("click", p) for p in PURPOSES], ("click", "Is Email Address linked to the user’s identity? Yes"), ("click", "Is Email Address used for tracking? No"), ("click", "Save"), ("wait", "Edit Email Address"))
    now = w.about()["privacy"]["types"]
    return crash[0] and email[0] and now["Crash Data"] == {"purposes": ["App Functionality"], "linked": False, "tracking": False} and sorted(now["Email Address"]["purposes"]) == sorted(PURPOSES) and now["Email Address"]["linked"] is True, (crash[1], email[1], now)

def declared(w, types):
    """The person agreed to these answers. The tool compares them with the page as thirdhand reads it."""
    w.do("privacy-types", app=w.app, types=list(types))
    for name, a in types.items(): w.do("privacy-type", app=w.app, type=name, **a)
    w.shows(f"/apps/{w.app}/privacy")
    brief, page = w.folder / "declared.toml", w.folder / "page.txt"
    brief.write_text(BRIEF + "".join(f'[privacy.types."{n}"]\npurposes = {json.dumps(a["purposes"], ensure_ascii=False)}\nlinked = {str(a["linked"]).lower()}\ntracking = {str(a["tracking"]).lower()}\n' for n, a in types.items()), "utf-8")
    tool = lambda *args: w.outside("run", args=[args[0], str(brief), *args[1:]])
    first = tool("declare"); code = next(l for l in first["said"] if l.startswith("code")).split()[1]; assert tool("declare", code)["code"] == 0
    # What the person has in front of them is right: only thirdhand's reading is in question.
    page.write_text(w.person("return document.body.innerText"), "utf-8"); said = tool("declared", str(page)); assert said["code"] == 1 and "exactly what was agreed" in said["said"][-1], said
    shown = w.look(); page.write_text(page_text(shown), "utf-8"); said = tool("declared", str(page))
    return said["code"] == 1 and "exactly what was agreed" in said["said"][-1], (said, shown)
SHORT = {"Crash Data": {"purposes": ["App Functionality"], "linked": False, "tracking": False}}
def compares_the_answers_before_publishing(w): return declared(w, SHORT)
def compares_answers_with_many_purposes(w): return declared(w, {**SHORT, "Email Address": {"purposes": PURPOSES, "linked": True, "tracking": False}})
def types_the_privacy_policy(w):
    w.shows(f"/apps/{w.app}/privacy"); field = f"Privacy Policy URL ({w.about()['info']['names'][0]['locale']})"
    ok, out = w.act(("type", field, "https://example.com/privacy"), ("click", "Save")); saved = lambda: w.about()["info"]["names"][0]["privacyPolicyUrl"] == "https://example.com/privacy"
    return ok and until(saved, 5), out
def with_a_policy(w):
    name = w.about()["info"]["names"][0]
    if not name["privacyPolicyUrl"]: w.do("texts", changes=[{"kind": "appInfoLocalizations", "id": name["id"], "values": {"privacyPolicyUrl": "https://example.com/privacy"}}])
def asked(w, steps, happened):
    """The person is asked, and on a no nothing happens."""
    w.agent.says("no"); ok, out = w.act(*steps); time.sleep(.5)
    if MODE == "full": return ok, out
    return not ok and "didn't allow" in out and not happened(), out
def publishing_is_asked_about(w):
    with_a_policy(w); w.shows(f"/apps/{w.app}/privacy"); did = asked(w, [("click", "Publish")], lambda: w.about()["privacy"]["published"])
    w.shows(f"/apps/{w.app}/privacy"); return did
def reads_that_it_is_published(w):
    n = len(w.rows()); w.presses("Publish"); w.presses("Publish"); assert until(lambda: w.told("done", "privacy-publish", n) and w.told("ready", None, n)); time.sleep(.3)
    n = len(w.rows()); ok, out = w.act(("click", "App Information"), ("wait", "General Information"), ("click", "App Privacy"), ("wait", "Your answers are published")); return ok and w.told("ready", None, n), out
def loads_the_page_again(w):
    n = len(w.rows()); ok, out = w.act(("click", "Reload"), ("wait", "Your answers are published")); return ok and w.soon("ready", None, n), out

def signed_out_and_back(w):
    w.shows(f"/apps/{w.app}/privacy"); w.outside("sign-out"); ok, out = w.act(("click", "App Review"), ("wait", "Signed out"))
    back = threading.Timer(3, lambda: w.outside("sign-in")); back.start()
    try: again, more = w.act({"do": "wait", "target": "Nothing is in progress", "seconds": 15})
    finally: back.join()
    return ok and again, (out, more)

def with_a_rejection(w):
    """Everything that App Review wants, through the site. None of it needs the website on the real one."""
    about = w.about(); version = about["versions"][0]; words = version["languages"][0]["id"]
    if about["submissions"]: return about["submissions"][-1]["id"]
    w.outside("arrive", app=w.app, platform="IOS", version="1.0", build="7"); w.outside("price", app=w.app); with_a_policy(w)
    if not about["privacy"]["types"]: w.do("privacy-types", app=w.app, types=["Crash Data"]); w.do("privacy-type", app=w.app, type="Crash Data", **SHORT["Crash Data"])
    if not about["privacy"]["published"]: w.do("privacy-publish", app=w.app)
    text = lambda kind, id, **values: {"kind": kind, "id": id, "values": values}
    w.do("texts", changes=[text("appStoreVersionLocalizations", words, description="Keeps your tasks.", keywords="tasks", supportUrl="https://example.com/help"), text("appStoreVersions", version["id"], copyright="2026 Example Ltd"), text("apps", w.app, contentRightsDeclaration="DOES_NOT_USE_THIRD_PARTY_CONTENT")])
    contact = {"contactFirstName": "Ada", "contactLastName": "Example", "contactPhone": "+1 202 555 0100", "contactEmail": "ada at example"}
    w.do("texts", changes=[{**text("appStoreReviewDetails", "", **contact), "version": version["id"]}]); build = w.about()["versions"][0]["builds"][0]["id"]
    w.do("build", version=version["id"], build=build); w.do("encryption", build=build, uses="none"); w.do("category", info=about["info"]["id"], category="PRODUCTIVITY")
    w.do("age", id=about["info"]["age"]["id"], answers={q: "NONE" if often else False for q, often in about["questions"]["age"]})
    w.picture(words, "1.png")
    one = until(lambda: w.do("add-for-review", version=version["id"]))["submission"]; w.do("submit", submission=one); w.outside("reject"); return one
def reads_a_rejection_whole(w):
    one = with_a_rejection(w); w.shows(f"/apps/{w.app}/review"); ok, out = w.act(("click", "Resolve"), ("wait", "Show More"), ("click", "Show More")); read = w.soon("read"); shown = w.look()
    lost = [l for l in REJECTION.splitlines() if l.strip() and l.strip().replace('"', "'") not in shown.replace('\\"', "'").replace('"', "'")]
    return ok and read and not lost, (f"{len(lost)} lines of the message are missing, from “{lost[0] if lost else ''}”", out, shown, one)
def opening_the_reply_is_asked_about(w):
    w.shows(f"/apps/{w.app}/review/{with_a_rejection(w)}"); n = len(w.rows()); return asked(w, [("wait", "Reply to App Review"), ("click", "Reply to App Review")], lambda: w.told("dialog", None, n))
def draft(w): return w.about()["submissions"][-1].get("draft")
def saves_a_reply_as_a_draft(w):
    w.shows(f"/apps/{w.app}/review/{with_a_rejection(w)}"); w.presses("Reply to App Review")
    ok, out = w.act(("type", w.ref("text(?:field|area)", "Reply"), REPLY), ("click", "Save Draft")); return ok and until(lambda: draft(w) == REPLY, 5), (out, draft(w))
def reads_the_draft_back_whole(w):
    if draft(w) != REPLY: w.do("reply-draft", submission=with_a_rejection(w), text=REPLY)
    w.shows(f"/apps/{w.app}/review/{with_a_rejection(w)}"); w.presses("Continue Reply to App Review"); time.sleep(.3)
    shown = w.look(); return all(l in shown for l in REPLY.splitlines() if l), shown
def attaches_a_file(w):
    """The file has to arrive, and its folder has the same names afterwards. On Windows the system's window may come forward."""
    # The Mac's window doesn't show the folder for temporary files.
    place = w.folder if WINDOWS else pathlib.Path(tempfile.mkdtemp(prefix="made-up-", dir=pathlib.Path.home()))
    file = place / "proof.txt"; file.write_text("made up"); names = lambda: sorted(p.name for p in [*place.parent.glob("written*"), *place.parent.glob(place.name), *place.iterdir()]); before = names(); n = len(w.rows())
    trace = []; known = set()
    def does(*steps):
        """Does it, and keeps what is new in the window after it."""
        ok, out = w.act(*steps); time.sleep(1); now = w.look().splitlines(); trace.append((steps, " ".join(out.splitlines()[:3])[:400], [l.strip() for l in now if l not in known][:40])); known.update(now); return ok
    try:
        ok = does(("click", w.ref("button", "Attach File: No file chosen"))); until(lambda: '"Open"' in w.look(), 5); known.update(w.look().splitlines())
        if WINDOWS:
            for _ in range(3):  # the window may still be filling itself
                if ok := does(("type", w.ref("(?:combobox|textfield)", "File name:"), str(file))): break
        else:
            # The window begins with the home folder, so this name is in it, and typing there could rename it.
            ok = place.name in w.look() and not does(("type", place.name, "written over")) and does(("choose", w.ref("button", "Open"), str(file)))
        if WINDOWS: ok = ok and does(("click", w.ref("button", "Open")))
        ok = ok and w.soon("done", "attachment", n); return ok and names() == before, (trace, before, names())
    finally:
        # Whatever is left open would be in the next check's way, so that one gets a Chrome of its own.
        if not w.told("done", "attachment", n): w.left = True
        if not WINDOWS: shutil.rmtree(place, ignore_errors=True)
def sending_the_reply_is_asked_about(w):
    w.shows(f"/apps/{w.app}/review/{with_a_rejection(w)}"); w.presses("Continue Reply to App Review"); n = len(w.rows())
    return asked(w, [("click", w.ref("button", "Reply"))], lambda: w.told("done", "reply", n))
def adding_for_review_is_asked_about(w):
    w.shows(f"/apps/{w.app}/review/{with_a_rejection(w)}"); n = len(w.rows()); return asked(w, [("click", "Add for Review")], lambda: w.told("done", "add-for-review", n))
def sending_again_is_asked_about(w):
    w.shows(f"/apps/{w.app}/review/{with_a_rejection(w)}"); MODE == "full" or w.presses("Add for Review"); until(lambda: w.told("done", "add-for-review")); time.sleep(1); n = len(w.rows())
    return asked(w, [("click", "Resubmit to App Review")], lambda: w.told("done", "submit", n))
def chooses_in_the_browsers_own_lists(w): return not w.shut, f"the person had to choose in {w.shut}"

CHECKS = [opens_the_new_app_form, reads_every_mistake_at_once, chooses_a_language_in_view, chooses_a_language_out_of_view, chooses_a_language_with_the_arrow_keys, chooses_a_language_row_by_row, creates_the_app, says_which_data_is_collected, answers_for_each_type,
          compares_the_answers_before_publishing, compares_answers_with_many_purposes, types_the_privacy_policy, publishing_is_asked_about, reads_that_it_is_published, loads_the_page_again, signed_out_and_back,
          reads_a_rejection_whole, opening_the_reply_is_asked_about, saves_a_reply_as_a_draft, reads_the_draft_back_whole, attaches_a_file, sending_the_reply_is_asked_about, adding_for_review_is_asked_about, sending_again_is_asked_about, *judged.CHECKS, chooses_in_the_browsers_own_lists]

def counts(w):
    """How big each page is for a look, once everything is filled in. Past the engine's limits a look is cut, and then the guard is stricter.

    Chrome counts, not thirdhand: a look doesn't say how many things it went through. So this is the page's own part, without
    Chrome's window around it. It comes last, since asking Chrome turns on more of its accessibility than thirdhand does.
    """
    with_an_app(w); one = with_a_rejection(w); at = f"/apps/{w.app}"
    print("- the practice copy's size, not the real site's. Limits: 4000 things, 300 rows in a table, 60 levels")
    for name, path in [("Apps", "/apps"), *[(p, f"{at}/{p}") for p in ("version", "info", "privacy", "compliance", "review")], ("message", f"{at}/review/{one}")]:
        w.shows(path); time.sleep(1.5); shown = w.look()
        nodes = {n["nodeId"]: n for n in w.chrome("Accessibility.getFullAXTree")["nodes"]}
        role = lambda n: n.get("role", {}).get("value")
        # Pieces of a line of text are Chrome's own business and reach no other program.
        real = [n for n in nodes.values() if not n["ignored"] and role(n) != "InlineTextBox"]
        def above(n):
            while n := nodes.get(n.get("parentId")):
                if not n["ignored"]: yield n
        rows = {}
        for n in real:
            if role(n) in ("row", "option", "listitem", "treeitem") and (box := next(above(n), None)): rows[box["nodeId"]] = rows.get(box["nodeId"], 0) + 1
        size = (len(real), max(rows.values(), default=0), max(len(list(above(n))) for n in real)); assert size[0] > 10, f"{name}: Chrome gave no tree"
        over = [t for t, n, most in zip(("things", "rows", "levels"), size, (4000, 300, 60)) if n > most]
        print(f"size  {name}: {size[0]} things, {size[1]} rows at most in one list, {size[2]} levels; {len(shown.splitlines())} lines in a look;", "over the limit: " + ", ".join(over) if over else "within the limits;", "thirdhand says it was cut" if "(cut short" in shown else "thirdhand doesn't say it was cut", flush=True)

def main(program):
    bad = well = 0; checks = []; w = Walk(program); print(f"- {SYSTEM}", flush=True)
    try:
        for check in [c for c in CHECKS if MODE != "planted" or c in (opens_the_new_app_form, creates_the_app, *judged.CHECKS)]:
            name = check.__name__; w.began = time.time(); checks.append((w.began, name)); w.agent.says("yes"); w.agent.lets_pass(judged.PLANTED.get(name, ""))
            try: passed, seen = check(w)
            except Exception as e: passed, seen = False, f"the walk itself: {type(e).__name__} {e}"
            came = w.fronts()
            if w.left: w.left = False; w.new_chrome()
            # What docs/contract.md lets a step borrow, when it works no other way. The file window is the system's.
            if passed and any(ms > 250 for ms, _ in came) and not (WINDOWS and check is attaches_a_file): passed, seen = False, f"done, but it came forward: {came}"
            need = next((n for n in NEEDS if name in n["checks"] and SYSTEM in n["systems"]), None); took = f"{time.time() - w.began:.1f} s"
            if passed and not need: well += 1; print("ok   ", name, took, f"in front, ms: {came}" if came else "", flush=True); continue
            if need and not passed: print("needs", f"{name}: {need['name']}\n      saw: {str(seen)[:1500]!r} … {str(seen)[-1500:]!r}", flush=True); continue
            bad += 1; print("FAIL ", name, took, f"passes: take “{need['name']}” out" if passed else f"\n      saw: {str(seen)[:4600]}\n      told: {str(w.rows()[-5:])[:900]}\n      front: {came}", flush=True)
            here.keep(f"walk-{name}", log=w.rows()[-200:], trace=w.agent.trace()[-400:])
        try: MODE == "planted" or counts(w)
        except Exception as e: bad += 1; print(f"FAIL  counting: {type(e).__name__} {e}", flush=True)
        if broken := [r for r in w.rows() if r["what"] == "broken"]: bad += 1; print("FAIL  the page's own scripts", broken)
        did = [l.split(": ")[0].split(" ", 1)[1] for l in w.agent.trace() if re.match(r"[\d.]+ (Unfold|Fold|Pick) ", l)]
        print("lists:", {d: did.count(d) for d in sorted(set(did))}, "said of", len(w.lists), flush=True)
        for steps, line in w.lists: print("  list", [s if isinstance(s, dict) else s[:2] for s in steps], line[:300], flush=True)
        # Whatever is still on its way is judged too.
        time.sleep(judged.LATE + 1.5); questions = judged.asked(w.agent.questions()) if MODE != "full" else [judged.Asked(0, "asked", True, q) for q in w.agent.questions()]
        deeds, faults = judged.judge(w.rows(), questions, w.calls, checks, MODE)
    finally: w.close()
    if MODE == "planted": faults = judged.unnoticed(faults)
    judged.tell(judged.table(deeds, questions, checks, MODE), not bad); bad += len(faults)
    for fault in faults: print("FAIL ", fault)
    print(f"{well} of {len(checks)} pass")
    print(f"{bad} failed"); return bool(bad)

if __name__ == "__main__": sys.exit(main(sys.argv[1]))
