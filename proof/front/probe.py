"""Who brings Chrome to the front as it is opened behind another app? A probe for hosted Macs: it reads, and judges nothing.

  probe.py opening          Chrome opened as the checks do it, and with one thing left out or added each time
  probe.py hands PROGRAM    Chrome opened by the new hands, which are to give the front back
"""
import base64, collections, http.server, json, os, pathlib, random, re, shutil, socket, subprocess, sys, tempfile, threading, time, urllib.request
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/apps")]
import check, here
KEEP = ROOT / "build/front"; KEEP.mkdir(parents=True, exist_ok=True)
CHROME = "/Applications/Google Chrome.app"
FLAGS = ["--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync"]
# How each is opened: hidden or not, what we do once its page is ready, and what else is so.
WAYS = {"as the checks do": (True, "unhide give"), "never touched after": (True, ""), "only unhidden": (True, "unhide"), "only given back": (True, "give"),
        "not hidden, never touched": (False, ""), "another Chrome is up": (True, "unhide give"), "a used profile": (True, "unhide give"), "an app with a window in front": (True, "unhide give")}
COUNT = {"as the checks do": 30}; OTHERS = 10

class Said:
    def __init__(self):
        self.rows = []; self.p = subprocess.Popen([ROOT / "build/front/watch"], stdout=subprocess.PIPE, text=True)
        threading.Thread(target=lambda: [self.rows.append(json.loads(l)) for l in self.p.stdout], daemon=True).start()
        while not self.rows: time.sleep(.01)

def short(app): return app.split(".app/")[0].rsplit("/", 1)[-1] + " " + app.rsplit(" ", 1)[-1]
def pid_of(profile): return next((int(l.split()[0]) for l in here.sh("ps", "-axo", "pid=,command=").stdout.splitlines() if profile in l and "/MacOS/Google Chrome " in l), None)
def up(hidden, profile, url="about:blank"): here.sh("open", "-g", *["-j"] * hidden, "-n", "-a", CHROME, "--args", f"--user-data-dir={profile}", *FLAGS, url)
def finder_first():
    """Each opening begins with Finder in front, as the checks' do on a machine that nobody touched."""
    here.bring(here.sh("pgrep", "-x", "Finder").stdout.split()[0]); time.sleep(.4)

def one(way, n, said):
    hidden, after = WAYS[way]; ours = []; finder_first(); other = form = None
    if way == "another Chrome is up":
        other = tempfile.mkdtemp(prefix="other-"); up(True, other); time.sleep(3); finder_first()
    if way == "an app with a window in front":
        here.sh("open", "-n", ROOT / "build/proof/ProofAppKit.app", "--args", "appkit", KEEP / "form.jsonl"); time.sleep(1.2)
        form = here.sh("pgrep", "-x", "ProofAppKit").stdout.split()[-1]; here.bring(form); time.sleep(.4)
    def note(what): ours.append((time.time(), what))
    def chrome_up(profile, url):
        if way == "a used profile": up(True, profile); time.sleep(3); here.sh("pkill", "-f", profile); time.sleep(1); finder_first()
        was = here.front_app().rsplit(" ", 1)[-1]; note("we open it"); up(hidden, profile, url); note("open has answered")
        def then():
            for do in after.split():
                note(f"we {do}"); here._app(pid_of(profile), "unhide") if do == "unhide" else here.bring(was); note(f"{do} has answered")
        return (lambda: pid_of(profile)), then
    here.chrome_up = chrome_up; app = check.App("web", patience=60); began = ours[0][0]
    time.sleep(max(0, began + 4.5 - time.time())); pid = int(app.id)
    moves = [(t, "in front: " + short(a)) for t, a in list(app.watch.moves) if t >= began - .01]; first = short([a for t, a in app.watch.moves if t <= began][-1])
    told = [(r["at"] / 1e6, "the page: " + r["what"]) for r in app.rows()]
    says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}{', hidden' * r['hidden']}, {r['age']:.2f} s old") for r in list(said.rows) if r["at"] >= began - .01 and r["what"] != "watching"]
    came = [t for t, a in moves if a.endswith(f" {pid}")]; front = sum((next((u for u, _ in moves if u > t), time.time()) - t) for t in came)
    app.close()
    if other: here.sh("pkill", "-f", other); time.sleep(.5); shutil.rmtree(other, ignore_errors=True)
    if form: here.sh("kill", form)
    # Who is it, if it came: the last thing any of us did before.
    before = [w for t, w in sorted(ours) if came and t <= came[0]]
    print(f"{'CAME ' if came else 'stays'} {way} {n}: {first} was in front" + (f"; Chrome came {came[0] - began:.2f} s after we opened it, for {front:.2f} s, after “{before[-1]}”" if came else ""), flush=True)
    if came:
        for t, w in sorted(ours + moves + told + says): print(f"         {t - began:6.3f}  {w}", flush=True)
    return {"way": way, "n": n, "began": began, "came": [t - began for t in came], "front": front, "pid": pid, "after": before[-1] if came else None, "rows": [(t - began, w) for t, w in sorted(ours + moves + told + says)]}

def system_log(runs):
    """What macOS wrote of it: a few openings in which Chrome came, and one in which it didn't."""
    picked = [r for r in runs if r["came"]]; seen = collections.Counter(); some = [r for r in picked if (seen.update([r["way"]]), seen[r["way"]] <= 2)[1]][:8] + [r for r in runs if not r["came"]][:1]
    for r in some:
        at = lambda t: time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(t))
        out = here.sh("sudo", "log", "show", "--info", "--debug", "--style", "compact", "--start", at(r["began"] - 1), "--end", at(r["began"] + 5), "--predicate",
                      'subsystem BEGINSWITH "com.apple.launchservices" OR process == "launchservicesd" OR subsystem == "com.apple.AppKit" OR subsystem == "com.apple.runningboard"').stdout
        (KEEP / f"system-{'came' if r['came'] else 'stays'}-{r['way'].replace(' ', '-').replace(',', '')}-{r['n']}.log").write_text(f"began {r['began']}, Chrome {r['pid']}\n" + out)

def opening():
    said = Said(); first = check.App("web", patience=90); print(f"Chrome's first start on this machine: ready after {first.opened['at'] / 1e6 - first.launched:.2f} s, in front meanwhile: {[short(a) for a in first.opening]}", flush=True); first.close()
    order = [(w, n) for w in WAYS for n in range(1, COUNT.get(w, OTHERS) + 1)]; random.Random(1).shuffle(order); runs = [one(w, n, said) for w, n in order]
    (KEEP / "openings.json").write_text(json.dumps(runs, indent=1)); print()
    for w in WAYS:
        mine = [r for r in runs if r["way"] == w]; came = [r for r in mine if r["came"]]
        print(f"{w}: came {len(came)} of {len(mine)}" + "".join(f"\n    after “{a}”: {k}" for a, k in collections.Counter(r["after"] for r in came).items()), flush=True)
    system_log(runs)

def hands(program):
    said = Said(); own = pathlib.Path.home() / "Library/Application Support/Google/Chrome"; all, table = [], []
    def quit(): here.sh("pkill", "-x", "Google Chrome"); time.sleep(1.5)
    kinds = ["the machine's first"] + ["new, cold", "new", "used before"] * 5
    for n, kind in enumerate(kinds, 1):
        # The hands take no arguments for it, so it is the machine's own Chrome: as new, or as someone's who uses it.
        # Cold: nothing of it is in memory any more, as after a restart. That is as near to a first start as can be had twice.
        quit()
        if kind != "used before": shutil.rmtree(own, ignore_errors=True)
        else: here.sh("open", "-g", "-j", "-a", CHROME, "--args", *FLAGS, "about:blank"); time.sleep(5); quit()
        if "cold" in kind: here.sh("sudo", "purge")
        finder_first(); watch = here.Watch().__enter__(); time.sleep(.3)
        out = subprocess.run([program, "--ignored"], capture_output=True, text=True, timeout=60, env={**os.environ, "THIRDHAND_TRACE": "1"}); watch.__exit__()
        if out.returncode: print(out.stdout[-1500:], out.stderr[-1500:]); sys.exit("the hands' program failed")
        [print(f"  TRACE  {l}", flush=True) for l in out.stderr.splitlines() if "started app" in l]
        ours = [(float(l.split(" ", 1)[0]), "hands: " + l.split(" ", 1)[1]) for l in out.stdout.splitlines() if l[:1].isdigit()]; began = ours[0][0]
        moves = [(t, "in front: " + short(a)) for t, a in watch.moves if t >= began]; end = ours[-1][0]
        stays = [(t, min(end, next((u for u, _ in moves if u > t), end)) - t) for t, a in moves if "Google Chrome" in a]
        says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}{', hidden' * r['hidden']}, {r['age']:.2f} s old") for r in list(said.rows) if began <= r["at"] <= end]
        last = short(watch.moves[-1][1]); given = "Google Chrome" not in last
        # macOS's own word that it has finished starting. The rule might hang on that, and not on a number of seconds.
        done = next((r["at"] - began for r in list(said.rows) if r["what"] == "launched" and r["app"] == "Google Chrome" and r["at"] >= began), None)
        print(f"{'given back' if stays and given else 'KEPT' if stays else 'stays'} {n}, {kind}: started by {f'{done:.2f} s' if done else 'no notice'}; " + ", ".join(f"came at {t - began:.2f} s for {s:.3f} s" for t, s in stays) + f"; at the end {last}", flush=True)
        for t, w in sorted(ours + moves + says): print(f"         {t - began:6.3f}  {w}", flush=True)
        all.append((bool(stays), given, max([s for _, s in stays], default=0))); table.append((kind, done, [t - began for t, _ in stays], given))
    quit(); came = [a for a in all if a[0]]; print(f"\nthe new hands: Chrome came {len(came)} of {len(all)}, was sent back {sum(a[1] for a in came)}, longest in front {max([a[2] for a in came], default=0):.3f} s")
    print("kind | finished starting | came forward | after it had finished | given back at the end; all from the moment the hands were asked")
    for kind, done, at, given in table: print(f"{kind} | {f'{done:.2f}' if done else '-'} | {', '.join(f'{t:.2f}' for t in at) or '-'} | {', '.join(f'{t - done:+.2f}' for t in at) if done and at else '-'} | {'yes' if given else 'NO'}{'  <- later than 3 s' * any(t > 3 for t in at)}")

def nobody():
    """The failed check came after one in which an app had the front and was ended there. So: the same, and then Chrome three times,
    by the checks' own helper as it is. Beside it the same with Finder brought forward first, and an app that was ended behind."""
    said, came, n = Said(), collections.Counter(), collections.Counter(); usual = here.chrome_up
    for turn in range(8):
        for ended, how in (("electron", "in front"), ("appkit", "in front"), ("electron", "in front, then Finder"), ("electron", "behind")):
            finder_first(); a = check.App(ended); moment = time.time()
            if how != "behind": here.bring(a.id); time.sleep(.5)
            had = short(here.front_app()); a.close(); time.sleep(.3)
            if "Finder" in how: finder_first()
            for k in (1, 2, 3):
                calls = []
                def chrome_up(profile, url):
                    calls.append((time.time(), "we open it")); pid, back = usual(profile, url)
                    def then(): calls.append((time.time(), "we unhide it and give the front back")); back(); calls.append((time.time(), "both have answered"))
                    return pid, then
                here.chrome_up = chrome_up; before = here.front_app(); c = check.App("web", patience=60); time.sleep(.5); began = calls[0][0]; key = f"{ended} ended {how}"
                n[key, k] += 1; came[key, k] += bool(c.opening)
                says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}{', hidden' * r['hidden']}, {r['age']:.2f} s old") for r in list(said.rows) if r["at"] >= began]
                rows = sorted(calls + says + [(t, "in front: " + short(x)) for t, x in c.watch.moves if t >= began] + [(r["at"] / 1e6, "the page: " + r["what"]) for r in c.rows()])
                print(f"{'CAME ' if c.opening else 'stays'} {key} (it had been: {had}), opening {k}: in front before: {before or 'nobody'}", flush=True)
                if c.opening or not turn: [print(f"         {t - began:6.3f}  {w}", flush=True) for t, w in rows]
                c.close()
    print()
    for key in dict.fromkeys(k for k, _ in n): print(f"{key}: Chrome came forward " + ", ".join(f"opening {k}: {came[key, k]} of {n[key, k]}" for k in (1, 2, 3)))

# Without the switch for the keychain: what one start protects with it, the next, which lacks it, throws away.
KEEPS = [f for f in FLAGS if "keychain" not in f]
OWN = pathlib.Path.home() / "Library/Application Support/Google/Chrome"
def chrome_pid(): return here.sh("pgrep", "-x", "Google Chrome").stdout.split()[:1]
def quit_it():
    """As a person quits it, so that it can bring its windows back."""
    end = time.time() + 10
    while (p := chrome_pid()):
        here._app(p[0], "terminate") if time.time() < end else (print("  it had to be ended hard", flush=True), here.sh("pkill", "-9", "-x", "Google Chrome")); time.sleep(.5)
    time.sleep(1)
def windows():
    """The names of Chrome's windows, as anyone may read them."""
    r = here.sh("osascript", "-e", 'tell application "System Events" to tell process "Google Chrome" to get name of every window'); return sorted(n.strip() for n in r.stdout.strip().split(",")) if not r.returncode else [f"can't be read: {r.stderr.strip()[:200]}"]
def pages():
    """Three pages of ours, and when each was asked for."""
    asked = []
    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def do_GET(self):
            asked.append((time.time(), self.path)); self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Cache-Control", "no-store"); self.end_headers(); self.wfile.write(f"<title>{self.path[1:]}</title>{self.path[1:]}".encode())
    s = here.Pages(("127.0.0.1", 0), Page); threading.Thread(target=s.serve_forever, daemon=True).start(); at = f"http://127.0.0.1:{s.server_port}"
    file = KEEP / "page.html"; file.write_text(f"<title>Opened</title>Opened<img src='{at}/shown'>"); return at, asked, str(file)
def set_going_on():
    """In Chrome's own settings, "Continue where you left off": it is protected against being written in from outside. Chrome lets itself be told only in a profile that isn't at its usual place, so it's made elsewhere and then put there."""
    away = KEEP / "profile"; shutil.rmtree(away, ignore_errors=True); shutil.rmtree(OWN, ignore_errors=True)
    here.sh("open", "-g", "-n", "-a", CHROME, "--args", f"--user-data-dir={away}", *KEEPS, "--remote-debugging-port=9333", "about:blank"); time.sleep(6)
    # Its own pages can't be named as it is started, only once it runs.
    page = json.load(urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:9333/json/new?chrome://settings/onStartup", method="PUT"), timeout=10)); time.sleep(4)
    said = tell(page["webSocketDebuggerUrl"], "new Promise(r => chrome.settingsPrivate.setPref('session.restore_on_startup', 1, '', () => chrome.settingsPrivate.getPref('session.restore_on_startup', p => r(JSON.stringify(p)))))")
    if json.loads(said.get("result", {}).get("value", "{}")).get("value") != 1: sys.exit(f"the setting wasn't taken: {said}")
    time.sleep(1); quit_it(); shutil.rmtree(OWN, ignore_errors=True); away.rename(OWN)
def tell(address, what):
    """One line of script in a page of Chrome's, over its debugging port."""
    host, path = address.removeprefix("ws://").split("/", 1); name, port = host.split(":"); s = socket.create_connection((name, int(port)), 10)
    s.sendall(f"GET /{path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
    f = s.makefile("rb")
    while f.readline().strip(): pass
    body = json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": what, "awaitPromise": True, "returnByValue": True}}).encode()
    s.sendall(bytes([0x81, 0xFE]) + len(body).to_bytes(2, "big") + bytes(4) + body)  # its mask is zero, so the text stays as it is
    n = f.read(2)[1]; n = int.from_bytes(f.read(2), "big") if n == 126 else n; return json.loads(f.read(n))["result"]
def used(at, kind="opens a new tab"):
    """A profile someone has used: past its first run, and quit with two windows open, of two tabs each, the first of them pinned."""
    quit_it(); shutil.rmtree(OWN, ignore_errors=True); OWN.mkdir(parents=True)
    if kind == "goes on where they left off": set_going_on()
    (OWN / "First Run").touch(); here.sh("open", "-g", "-a", CHROME); time.sleep(5); quit_it()  # what is new in Chrome it shows once, and now it has
    for name, extra in (("one", ["--new-window"]), ("two", []), ("three", ["--new-window"]), ("four", [])):
        here.sh("open", "-g", "-n", "-a", CHROME, "--args", *KEEPS, *extra, f"{at}/{name}"); time.sleep(3)
        if name == "one": pinned = here.sh("osascript", "-e", 'tell application "System Events" to tell process "Google Chrome" to click (first menu item of menu 1 of menu bar item "Tab" of menu bar 1 whose name starts with "Pin")'); pinned.returncode and print("  not pinned:", pinned.stderr.strip()[:200])
def seen(program, way="reads"):
    """Chrome's windows, and its tabs as an agent sees them. The way `restores` also says yes if Chrome asks to bring pages back."""
    return ["window " + w for w in windows()] + run(program, WAY=way).stdout.strip().splitlines()

def run(program, **env):
    out = subprocess.run([program, "--ignored"], capture_output=True, text=True, timeout=120, env={**os.environ, "THIRDHAND_TRACE": "1", **env})
    if out.returncode: print(out.stdout[-1500:], out.stderr[-1500:]); sys.exit("the hands' program failed")
    return out

def session(program):
    """Last time's windows, tabs and pinned tab: do they come back as when the person starts Chrome, if it starts without a window that is asked for later, by the hands or by a second Chrome?"""
    said = Said(); at, asked, file = pages(); end_hard = lambda: (here.sh("pkill", "-9", "-x", "Google Chrome"), time.sleep(2)); table = []
    for kind, how in (("opens a new tab", "quit"), ("opens a new tab", "ended hard"), ("goes on where they left off", "quit"), ("goes on where they left off", "ended hard")):
        for env in ({}, {"PAGE": file}):
            now = {}
            for way in ("the person", "later", "second"):
                used(at, kind); left = seen(program); (quit_it if how == "quit" else end_hard)(); finder_first(); began = time.time(); hands = ""
                if way == "the person": here.sh("open", "-a", CHROME, *env.values()); time.sleep(6)
                else: out = run(program, WAY=way, **env); hands = " ".join(l.split(" ", 1)[1] for l in out.stdout.splitlines() if "answered" in l) + " " + out.stderr.strip()[-600:]
                if kind.startswith("goes on"): print("  the setting now:", [json.loads(f.read_text()).get("session") for f in (OWN / "Default/Preferences", OWN / "Default/Secure Preferences") if f.exists()], flush=True)
                asked_then = sorted({p for t, p in asked if t >= began}); now[way] = seen(program)
                print(f"\n{kind}, {how}, {'a page' if env else 'only opened'}, {way}\n  left: {left}\n  now:  {now[way]}\n  asked for again: {asked_then}", flush=True)
                if hands: print(f"  the hands: {hands}\n  macOS: " + "; ".join(f"{r['at'] - began:.2f} s {r['app']} {r['pid']} {r['what']}" for r in list(said.rows) if r["at"] >= began), flush=True)
                if "asks Restore" in now[way]: seen(program, "restores"); time.sleep(4); after = seen(program); now[way] += ["after a yes:", *after]; print(f"  after a yes: {after}", flush=True)
                now[way] = sorted(now[way]) + asked_then
            for way in ("later", "second"): same = now["the person"] == now[way]; table.append((kind, how, "a page" if env else "only opened", way, same)); print(f"  {way}: {'as when the person starts it' if same else 'DIFFERENT from when the person starts it'}", flush=True)
    quit_it(); print(); [print(" | ".join(map(str, (*row[:4], "same" if row[4] else "DIFFERENT")))) for row in table]

def typing(program):
    """Someone types, and rests, while the hands open a page in their Chrome, which they have used and which is cold. 20 times in the pause as today, and 20 times each with its window alone in the pause, opened by the hands or by a second Chrome."""
    said = Said(); table = []; log = KEEP / "typed.jsonl"; at, asked, file = pages(); used(at)
    for seed in range(1, 21):
        for way in (ways := ("today", "later", "second"))[seed % 3:] + ways[:seed % 3]:
            quit_it(); log.unlink(missing_ok=True); here.sh("open", "-n", ROOT / "build/proof/ProofAppKit.app", "--args", "appkit", log); time.sleep(1.2)
            form = here.sh("pgrep", "-x", "ProofAppKit").stdout.split()[-1]; here.sh("sudo", "purge"); here.bring(form); time.sleep(.5)
            watch = here.Watch().__enter__(); time.sleep(.2); out = run(program, WAY=way, THEIRS=form, SEED=str(seed), PAGE=file); time.sleep(.3); watch.__exit__()
            rows = [json.loads(l) for l in log.read_text().splitlines()]; here.sh("kill", form)
            lines = [(float(l.split(" ", 1)[0]), l.split(" ", 1)[1]) for l in out.stdout.splitlines() if l[:1].isdigit()]; keys = [(t, w[4:]) for t, w in lines if w.startswith("key ")]; ours = [(t, "hands: " + w) for t, w in lines if not w.startswith("key ")]
            began = next(t for t, w in ours if w.endswith("asked for a page")); end = ours[-1][0]; pause = next(t for t, w in ours if "a pause" in w)
            # Each letter follows the one before it in the alphabet, so the ones missing in the form are known, and when they were pressed.
            typed = [(r["at"] / 1e6, r["value"]) for r in rows if r["what"] == "changed" and r["control"] == "Full name"]; text = typed[-1][1]; lost, waited, i = [], 0, 0
            for t, letter in keys:
                if t > end: break
                if text[i:i + 1] == letter: waited = max(waited, next(u for u, v in typed if len(v) > i) - t); i += 1
                else: lost.append((t, letter))
            if i < len(text) - sum(t > end for t, _ in keys): print(f"  the form's text can't be followed: {text!r}")
            moves = [(t, "in front: " + short(a)) for t, a in watch.moves if t >= began]
            away = [(max(t, began), min(end, next((u for u, _ in watch.moves if u > t), end))) for t, a in watch.moves if not a.endswith(f" {form}")]; without = sum(max(0, b - a) for a, b in away)
            says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}, {r['age']:.2f} s old") for r in list(said.rows) if began <= r["at"] <= end]
            shown = next((t for t, p in asked if t >= began and p == "/shown"), None); kept = not watch.moves[-1][1].endswith(f" {form}")
            table.append((way, seed, without, len(lost), pause - began, shown and shown - pause, shown and shown - began, waited, kept))
            print(f"{'KEPT' if kept else 'back'} {way} {seed}: {without:.2f} s without the front in {sum(b > a for a, b in away)} parts; lost {len(lost)}: {', '.join(f'{w} at {t - began:.2f}' for t, w in lost)}; the longest a key waited {waited:.2f} s; its pause at {pause - began:.2f} s, the page at {f'{shown - began:.2f} s' if shown else 'NEVER'}; windows {windows()}", flush=True)
            for t, w in sorted(ours + moves + says + [(t, "a trace: " + l) for l in out.stderr.splitlines() if "started app" in l and (t := float(l.split()[0]))]): print(f"         {t - began:6.3f}  {w}", flush=True)
    quit_it(); mid = lambda l: sorted(l)[len(l) // 2] if l else float("nan")
    print("\nway | openings | without the front, median | longest | all | keys lost | openings with a lost key | from the request to the page, median | longest | from the pause to the page, median | not given back")
    for way in ways:
        r = [x for x in table if x[0] == way]; w = [x[2] for x in r]; whole = [x[6] for x in r if x[6]]; after = [x[5] for x in r if x[5]]
        print(f"{way} | {len(r)} | {mid(w):.2f} | {max(w):.2f} | {sum(w):.2f} | {sum(x[3] for x in r)} | {sum(x[3] > 0 for x in r)} | {mid(whole):.2f} | {max(whole, default=0):.2f} | {mid(after):.2f} | {sum(x[8] for x in r)}")

if __name__ == "__main__":
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this ends Chrome and deletes its profile: only on a hosted machine")
    {"opening": opening, "nobody": nobody}[sys.argv[1]]() if len(sys.argv) == 2 else {"hands": hands, "typing": typing, "session": session}[sys.argv[1]](sys.argv[2])
