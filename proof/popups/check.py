"""Choosing in pop-ups behind the person: a page's list never opens, an app's own once, and one of ours that dies leaves none open.
What the app was told decides, and what the window server shows. Hosted Macs only."""
import http.server, json, os, pathlib, plistlib, shutil, signal, subprocess, sys, tempfile, threading, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path.insert(0, str(ROOT / "bench"))
import here
from here import OUT, sh
from mcp import Client, start

BUNDLE = ROOT / "build/ProofLists.app"; TOOL = BUNDLE / "Contents/MacOS/ProofLists"; bad = []
OPTIONS = ["Free", "Team", "Enterprise", "Team yearly", "Developer Tools", "Developer Tools, old", "Delete account"]
PAGE = """<!doctype html><meta charset=utf-8><title>Lists</title><label>Plan <select id=plan>%s</select></label>
<script>plan.onchange = () => fetch('/', {method: 'POST', body: plan.value})</script>""" % "".join(f"<option{' disabled' if o == 'Enterprise' else ''}>{o}</option>" for o in OPTIONS)

def build():
    TOOL.parent.mkdir(parents=True, exist_ok=True)
    (BUNDLE / "Contents/Info.plist").write_bytes(plistlib.dumps({"CFBundleIdentifier": "dev.purepoint.proof.lists", "CFBundleName": "ProofLists", "CFBundleExecutable": "ProofLists", "CFBundlePackageType": "APPL", "LSUIElement": True}))
    subprocess.run(["swiftc", "-O", "-swift-version", "5", pathlib.Path(__file__).with_name("lists.swift"), "-o", TOOL], check=True); subprocess.run(["codesign", "--force", "--sign", "-", BUNDLE], check=True)

class Lists:
    """What opened and closed on the screen, seen from outside."""
    def __init__(self):
        self.p = subprocess.Popen([TOOL, "watch"], stdout=subprocess.PIPE, text=True); self.all = []; self.p.stdout.readline()
        self.heard = threading.Condition(); threading.Thread(target=self.listen, daemon=True).start()
    def listen(self):
        for l in self.p.stdout:
            at, what, pid = l.split()
            with self.heard: self.all.append((int(at) / 1e6, what, int(pid))); self.heard.notify_all()
    def since(self, t, what="open"):
        if self.p.poll() is not None: sys.exit("nobody watches what opens any more")
        return [a for a in self.all if a[0] >= t and a[1] == what]
    def first(self, t, what, seconds):
        with self.heard: self.heard.wait_for(lambda: self.since(t, what), seconds); return next(iter(self.since(t, what)), None)

def end_app(): sh("pkill", "-f", "ProofLists app ")  # and not the one that watches

def check(name, ok, saw=""):
    print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True)
    if not ok: bad.append(name); here.keep(name)

def choose(c, app, told, lists, option, verb="choose"):
    """(answered ok, the answer, what the app was told, how many lists opened)"""
    began, before = time.time(), len(told()); steps = [(verb, "Plan", option)] if verb == "choose" else [(verb, "Plan")]
    ok, out, ms = c.act(app, *steps); time.sleep(.3); print(f"       {verb} {option}: {ms} ms", flush=True); return ok, out, told()[before:], len(lists.since(began))

def own_list(c, lists):
    """An app's own list."""
    file = OUT / "lists.txt"; file.unlink(missing_ok=True); sh("open", "-g", "-n", BUNDLE, "--args", "app", file)
    while not file.exists(): time.sleep(.05)
    told = lambda: file.read_text().splitlines(); app = "ProofLists"; pick = lambda o, v="choose": choose(c, app, told, lists, o, v); c.look(app)
    ok, out, got, opened = pick("Team"); check("the first choice opens the list once, and says for how long", ok and got == ["Team"] and opened == 1 and "was open for" in out, (out, got, opened))
    check("and it is shut again", lists.first(0, "shut", 1), lists.all)
    for o in ("Enterprise", "Free"): ok, out, got, opened = pick(o); check(f"{o} is chosen without opening it", ok and got == [o] and opened == 0 and "was open" not in out, (out, got, opened))
    ok, out, got, opened = pick("Team yearly"); check("a disabled option is told, and not pressed", not ok and "disabled" in out and not got, (out, got))
    ok, out, got, opened = pick("Takes Team"); check("what it took instead is told and put back, once", not ok and 'it shows "Team"' in out and 'Put back to "Free"' in out and got == ["Takes Team", "Free"], (out, got))
    ok, out, got, opened = pick("Takes last"); check("but nothing is pressed where a risky one is involved", not ok and "wasn't put back" in out and got == ["Takes last"], (out, got))
    ok, out, got, opened = pick("Starter"); check("an option that isn't there is told, with those that are", not ok and "no option" in out and "Enterprise" in out and not got, (out, got))

def dies(c, lists):
    """Ours is killed as soon as its list shows. The helper shuts it."""
    for _ in range(10):
        end_app(); start(refuse_all=True); c = Client(); file = OUT / "lists.txt"; file.unlink(missing_ok=True); time.sleep(.3)
        sh("open", "-g", "-n", BUNDLE, "--args", "app", file)
        while not file.exists(): time.sleep(.05)
        c.look("ProofLists"); us = int(sh("pgrep", "-f", "thirdhand serve").stdout.split()[0]); began = time.time()
        c.post("tools/call", {"name": "act", "arguments": {"app": "ProofLists", "steps": [{"do": "click", "target": "Plan"}]}})
        opened = lists.first(began, "open", 12); os.kill(us, signal.SIGKILL); killed = time.time(); shut = lists.first(began, "shut", 3)
        if opened and shut and shut[0] < killed + .001: continue  # it had shut it itself by then, so this says nothing
        check(f"a list is shut {(shut[0] - killed) * 1000 if shut else 0:.0f} ms after ours was killed with it open", opened and shut and shut[0] - killed < 1, lists.all[-4:]); return
    check("ours was never killed in time", False)

def page_list(c, lists):
    got = []
    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def answer(self, body=b""): self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
        def do_GET(self): self.answer(PAGE.encode())
        def do_POST(self): got.append(self.rfile.read(int(self.headers["Content-Length"])).decode()); self.answer()
    server = here.Pages(("127.0.0.1", 0), Page); threading.Thread(target=server.serve_forever, daemon=True).start(); profile = tempfile.mkdtemp(prefix="proof-")
    try:
        pid, back = here.chrome_up(profile, f"http://127.0.0.1:{server.server_port}/"); time.sleep(2); back(); app = str(pid()); c.look(app); pick = lambda o, v="choose": choose(c, app, lambda: list(got), lists, o, v)
        for o in ("Team", "Developer Tools", "Team yearly", "Free"):
            ok, out, told, opened = pick(o); check(f"a page's {o} is chosen with its list shut", ok and told[-1:] == [o] and opened == 0, (out, told, opened))
            print(f"       on the way the page was told {told[:-1]}", flush=True)
        ok, out, told, opened = pick("Enterprise"); check("a page's disabled option isn't chosen, and that is told", not ok and "no option" in out and not told, (out, told))
        ok, out, told, opened = pick("Tomato"); check("one that isn't there is told, and the old one is back", not ok and "no option" in out and '"Plan" = "Free"' in out and opened == 0, (out, told, opened))
        ok, out, told, opened = pick("", "click"); check("asked for, the options are listed, and the list shut", ok and "Team yearly" in out and not told and opened == 1 and lists.first(time.time() - 3, "shut", 1), (out, told, opened))
        ok, out, told, opened = pick("Team"); check("and one can be chosen after that", ok and told[-1:] == ["Team"] and opened == 0, (out, told, opened))
    finally: here.chrome_down(profile); server.shutdown(); time.sleep(.5); shutil.rmtree(profile, ignore_errors=True)

if __name__ == "__main__":
    if not here.CI: sys.exit("this opens windows: only on a hosted Mac, through a workflow")
    build(); start(refuse_all=True); c = Client(); lists = Lists(); own_list(c, lists); page_list(c, lists); dies(c, lists)
    end_app(); lists.p.kill(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
