"""Does a Chrome a person has set up stay behind when it is started, and how? With Chrome's usual profile, on a hosted Mac only: it is used here first as a person would."""
import http.server, json, os, pathlib, subprocess, sys, threading, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path.insert(0, str(ROOT / "bench"))
import here
from here import Watch, sh
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this uses Chrome's own profile: only on a hosted machine")
CHROME, ID, TOOL = "/Applications/Google Chrome.app", "com.google.Chrome", ROOT / "build/popup"; HOME = pathlib.Path.home() / "Library/Application Support/Google/Chrome"; PREFS = HOME / "Default/Preferences"
seen = []
class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        seen.append(self.path); b = f"<title>{self.path[1:]}</title>a page<script>requestAnimationFrame(() => fetch('/drawn' + location.pathname))</script>".encode()
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
server = here.Pages(("127.0.0.1", 0), Page); threading.Thread(target=server.serve_forever, daemon=True).start(); at = f"http://127.0.0.1:{server.server_port}/"
tool = lambda *a: json.loads(sh(TOOL, *a).stdout or "{}")
running = lambda: bool(tool("shown", ID).get("running"))
def until(s, f):
    end = time.time() + s
    while time.time() < end:
        if f(): return True
        time.sleep(.05)
    return False
def end(how):
    if how == "quit": tool("quit", ID)
    else: sh("pkill", "-9", "-x", "Google Chrome")
    if not until(8, lambda: not running()): sh("pkill", "-9", "-x", "Google Chrome"); until(5, lambda: not running()); print("   it had to be killed", flush=True)
    time.sleep(.5)
windows = 0
def used():
    """Two windows with pages, as after some work."""
    global windows
    sh("open", "-a", CHROME, at + "one"); until(15, lambda: "/drawn/one" in seen); sh("open", "-a", CHROME, at + "two"); time.sleep(1)
    sh("open", "-n", "-a", CHROME, "--args", "--new-window", at + "three"); time.sleep(1.5); windows = tool("shown", ID).get("windows on screen")
def come_back(yes):
    p = json.loads(PREFS.read_text()); p.setdefault("session", {})["restore_on_startup"] = 1 if yes else 5; PREFS.write_text(json.dumps(p))
WAYS = {"control, nothing done": lambda *u: None, "open -g": lambda *u: sh("open", "-g", "-a", CHROME, *u), "open -g -j": lambda *u: sh("open", "-g", "-j", "-a", CHROME, *u),
        "NSWorkspace": lambda *u: tool("start", "false", CHROME, *u), "NSWorkspace, hidden": lambda *u: tool("start", "true", CHROME, *u)}
def before(case):
    if case == "never used": end("kill") if running() else None; sh("rm", "-rf", HOME); return
    used()
    if case == "running": return
    end("kill" if case == "after a crash" else "quit"); come_back(case == "its windows come back")
def main():
    sh("open", "-a", "TextEdit", ROOT / "README.md"); time.sleep(2)
    for case in sys.argv[1:] or ("never used", "used, and quit", "its windows come back", "after a crash", "running"):
        for way, begin in WAYS.items():
            for url in ((), (at + "asked",)) * 3 if case == "running" else ((), (at + "asked",)):
                before(case); sh("open", "-a", "TextEdit"); settled = until(5, lambda: "TextEdit" in here.front_app()) and (time.sleep(1.5) or "TextEdit" in here.front_app()); seen.clear(); was = here.front_app(); state = tool("shown", ID)
                with Watch() as w:
                    until(2, lambda: w.moves); t0 = time.time(); begin(*url); until(3 if way.startswith("control") else 6, lambda: any(x.startswith("/drawn") for x in seen) if url else tool("shown", ID).get("running")); time.sleep(2.5)
                    after = tool("shown", ID); mid = time.time()
                    if any(after.get("hidden", [])): sh("osascript", "-l", "JavaScript", "-e", f"ObjC.import('AppKit'); $.NSRunningApplication.runningApplicationsWithBundleIdentifier('{ID}').objectAtIndex(0).unhide"); time.sleep(1.5)
                    then = tool("shown", ID); came = [(round(t - t0, 2), "shown again" if t > mid else "started", a.split("/")[-1]) for t, a in list(w.moves) if t > t0 and a != was]
                print(f"{case}{'' if case == 'never used' else f' ({windows} windows)'} | {way} | {'a page' if url else 'nothing asked'} | in front before: {was.split("/")[-1]}{"" if settled else ", NOT SETTLED"} | came forward: {came} | before {state.get('windows on screen')} hidden {state.get('hidden')} | started {after.get('windows on screen')} hidden {after.get('hidden')} | shown {then.get('windows on screen')} hidden {then.get('hidden')} front {then.get('in front')} | {seen}", flush=True)
                if running(): end("quit")
main()
