"""What a page hears when an option's name is typed into its shut list. Only for GitHub's hosted Macs: `try.py <browser>...`"""
import http.server, json, os, queue, subprocess, sys, tempfile, threading, time
from pathlib import Path

if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
    sys.exit("this opens browsers: only on a hosted machine")
HERE = Path(__file__).parent
LISTS = {
    "Plan": ["Choose", "Free", "Freelance", "Freelancer", "Team", "Team yearly"],
    "Land": ["Choose", "Estonia", "Éire", "Oman", "Österreich"],
    "Region": ["Choose"] + [f"Region {n}" for n in range(1, 301)],
}
TARGETS = [("Plan", "Free"), ("Plan", "Freelance"), ("Plan", "Team"), ("Plan", "Team yearly"), ("Land", "Österreich"), ("Land", "Éire"), ("Region", "Region 257")]
WAYS = ["type 30", "type 0", "whole", "set"]
PAGE = "<!doctype html><meta charset=utf-8><title>Lists</title>" + "".join(
    f"<p><select aria-label={name}>" + "".join(f"<option>{o}</option>" for o in options) + "</select>" for name, options in LISTS.items()
) + """<script>
const tell = what => fetch('/told', {method: 'POST', body: JSON.stringify(what)});
for (const list of document.querySelectorAll('select')) for (const kind of ['focus', 'keydown', 'keypress', 'input', 'change', 'blur', 'mousedown', 'click'])
  list.addEventListener(kind, e => tell({kind, at: performance.now(), key: e.key, shows: list.value, trusted: e.isTrusted, list: list.ariaLabel}));
(async () => { for (;;) { try {
  if (!(await fetch('/next' + location.search)).ok) continue;
  document.activeElement?.blur();
  for (const list of document.querySelectorAll('select')) list.selectedIndex = 0;
  await tell({kind: 'ready', at: performance.now()});
} catch { await new Promise(r => setTimeout(r, 200)); } } })();
</script>"""
told, asked = queue.Queue(), {b: queue.Queue() for b in ("chrome", "safari", "electron")}


class Server(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass

    def answer(self, text):
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(text.encode())

    def do_GET(self):
        if self.path.startswith("/next?"):
            try: asked[self.path.split("?")[1]].get(timeout=20)
            except queue.Empty: return self.send_error(503)
        self.answer(PAGE)

    def do_POST(self):
        told.put(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        self.answer("")


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
typist = subprocess.Popen([HERE / "out/typist"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
print(typist.stdout.readline().strip())


def do(line):
    typist.stdin.write(line + "\n")
    return typist.stdout.readline().strip()


def hear(seconds):
    end, out = time.monotonic() + seconds, []
    while (left := end - time.monotonic()) > 0:
        try: out.append(told.get(timeout=left))
        except queue.Empty: break
    return out


def reset():
    """All lists as at first, and long enough ago for the browser to begin a new word."""
    asked[browser].put(1)
    end = time.monotonic() + 5
    while time.monotonic() < end:
        if any(e["kind"] == "ready" for e in hear(0.1)): break
    else: print("   the page didn't answer")
    hear(1.1)


def front(): return subprocess.run("lsappinfo info -only name $(lsappinfo front)", shell=True, capture_output=True, text=True).stdout.strip()


BUNDLES = {"chrome": "com.google.Chrome", "safari": "com.apple.Safari", "electron": "com.github.Electron"}


def start(browser):
    address = f"http://127.0.0.1:{server.server_port}/?{browser}"
    if browser == "chrome":
        profile = tempfile.mkdtemp()
        subprocess.run(["open", "-g", "-n", "-a", "Google Chrome", "--args", "--no-first-run", "--no-default-browser-check", f"--user-data-dir={profile}", address], check=True)
    elif browser == "safari": subprocess.run(["open", "-g", "-a", "Safari", address], check=True)
    else: subprocess.Popen([HERE / "out/node_modules/.bin/electron", HERE / "electron.js", address], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(6)
    subprocess.run(["open", "-a", "TextEdit", str(HERE / "out/words.txt")], check=True)
    time.sleep(1.5)
    asks, found = do("app " + BUNDLES[browser]), do("find Plan")
    print(f"\n==== {browser}: {asks}; {found}; in front: {front()}")
    return found.startswith("found")


def once(name, option, way):
    reset()
    found = do(f"find {name}")
    if not found.startswith("found"): return {"way": way, "option": option, "error": found}
    focus = do("focus") if way != "set" else "-"
    hear(0.15)
    if way.startswith("open"):
        do(f"front {BUNDLES[browser]}"); time.sleep(0.4)
        said = do(f"open {option}")
        do("front com.apple.TextEdit")
    else: said = do(f"{way} {option}")
    heard = hear(0.7)
    shows = do("value")
    if "open true" in shows: do("escape"); time.sleep(0.3); shows += ", " + do("value")
    of = lambda kind: [(e["shows"], round(e["at"] - heard[0]["at"])) for e in heard if e["kind"] == kind]
    return {"way": way, "option": option, "focus": focus, "said": said, "keys": len(of("keydown")), "input": of("input"), "change": of("change"), "shows": shows, "front": front()}


for browser in sys.argv[1:]:
    if not start(browser): continue
    rows = []
    # Typing twice, since it can go one way or the other.
    for ways in (WAYS, WAYS[:2]):
        for way in ways:
            for name, option in TARGETS: rows.append(once(name, option, way)); print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    for option in ("Freelance", "Team yearly", "-"):
        for _ in range(3): rows.append(once("Plan", option, "open")); print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    print(f"\n== {browser}, in short: which options the page heard of (input / change), and what the list shows at the end")
    for r in rows:
        if "error" in r: print(f"{r['way']:8} {r['option']:12} {r['error']}"); continue
        names = lambda all: " > ".join(v for v, _ in all) or "nothing"
        right = r["shows"].split(" | ")[0] == r["option"]
        print(f"{r['way']:8} {r['option']:12} {'right' if right else 'WRONG'} | {names(r['input'])} / {names(r['change'])} | {r['shows']}" + (f" | {r['said']}" if r["way"] in ("set", "open") else ""))
    subprocess.run(["pkill", "-x", {"chrome": "Google Chrome", "safari": "Safari", "electron": "Electron"}[browser]])
    time.sleep(1)
