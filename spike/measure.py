"""Rust against the Swift prototype at reading, acting and hearing about changes. Opens windows: hosted Macs only.
measure.py read | act | events | memory [reads]. Raw data goes to bench/out/, a summary to stdout and the run's page."""
import ctypes, http.server, json, os, pathlib, random, statistics, subprocess, sys, tempfile, threading, time
if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("opens windows; runs only on GitHub's hosted machines")
ROOT = pathlib.Path(__file__).resolve().parent.parent; BUILD = ROOT / "build"; OUT = ROOT / "bench/out"; OUT.mkdir(parents=True, exist_ok=True)
READERS = {"swift": BUILD / "spike-swift", "swift again": BUILD / "spike-swift", "rust": BUILD / "spike-rust", "rust raw": BUILD / "spike-rust-raw"}
NAMES = """AXValueChanged AXTitleChanged AXUIElementDestroyed AXCreated AXLayoutChanged AXSelectedChildrenChanged AXSelectedRowsChanged AXSelectedCellsChanged AXRowCountChanged
AXSelectedTextChanged AXFocusedUIElementChanged AXFocusedWindowChanged AXMainWindowChanged AXWindowCreated AXSheetCreated AXDrawerCreated AXWindowMoved AXWindowResized AXMoved AXResized
AXMenuOpened AXMenuClosed AXMenuItemSelected AXAnnouncementRequested AXElementBusyChanged AXExpandedChanged AXRowExpanded AXRowCollapsed AXLiveRegionCreated AXLiveRegionChanged
AXLoadComplete AXInvalidStatusChanged AXUnitsChanged AXApplicationActivated AXApplicationDeactivated""".split()

def say(s=""):
    print(s, flush=True)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f: f.write(s + "\n")
def raw(name, data): (OUT / name).write_text(json.dumps(data))
def p(xs, q): xs = sorted(xs); return xs[min(len(xs) - 1, int(q * len(xs)))]
class Tool:
    def __init__(self, which, pid, **env):
        self.p = subprocess.Popen([READERS[which], str(pid)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE if env else None, text=True, env={**os.environ, **env})
    def send(self, line): self.p.stdin.write(line + "\n"); self.p.stdin.flush()
    def line(self):
        l = self.p.stdout.readline()
        if not l: raise SystemExit(f"{self.p.args} died")
        return l.rstrip("\n")
    def ask(self, line): self.send(line); return self.line()
    def until_dot(self): return list(iter(self.line, "."))
    def end(self): self.p.stdin.close(); err = self.p.stderr.read() if self.p.stderr else ""; self.p.wait(); return err
def pids(name): return set(map(int, subprocess.run(["pgrep", "-x", name], capture_output=True, text=True).stdout.split()))
def app(name):
    """Opens another copy of a test app behind everything, and waits until it can be read."""
    state, was = OUT / f"{name}-{time.time_ns()}.json", pids(name); subprocess.run(["open", "-g", "-n", BUILD / f"{name}.app", "--args", state], check=True)
    end = time.time() + 30
    while not state.exists() or not pids(name) - was:
        if time.time() > end: raise SystemExit(f"{name} didn't open")
        time.sleep(.02)
    return (pids(name) - was).pop(), state

def compare(title, unit, data, base="swift"):
    """data: {who: [ns]}. The ratio's interval comes from resampling rounds, since each round has one of each."""
    say(f"\n**{title}**\n\n| | median {unit} | slowest 5% from | median against {base} | slowest 5% against {base} |\n|---|---|---|---|---|")
    scale, rng, out = {"ms": 1e6, "µs": 1e3}[unit], random.Random(1), {}
    for who, xs in data.items():
        cells = []
        for q in (.5, .95):
            n, b = len(xs), data[base]; boots = []
            for _ in range(2000):
                at = [rng.randrange(n) for _ in range(n)]; boots.append(p([xs[i] for i in at], q) / p([b[i] for i in at], q))
            cells.append(f"{p(xs, q) / p(b, q):.3f} ({p(boots, .025):.3f} to {p(boots, .975):.3f})" if who != base else "1")
        say(f"| {who} | {p(xs, .5) / scale:.2f} | {p(xs, .95) / scale:.2f} | {cells[0]} | {cells[1]} |")

def read():
    pid, _ = app("HandOrders"); time.sleep(1)
    texts = {}
    for who in READERS: t = Tool(who, pid); t.send("text"); texts[who] = t.until_dot(); t.end()
    if len({tuple(t) for t in texts.values()}) != 1 or sum("[e" in l and " row " in l for l in texts["swift"]) != 60: raise SystemExit(f"they read different things: {texts}")
    say(f"All four read the same {len(texts['swift'])} lines, 60 rows among them.")
    (OUT / "read-text.txt").write_text("\n".join(texts["swift"]))
    # The same calls? Counted from outside, over ten reads.
    say("\n| over 10 reads | calls | in calls, ms | outside them, ms | share outside |\n|---|---|---|---|---|")
    counts = {}
    for who in ("swift", "rust", "rust raw"):
        t = Tool(who, pid, DYLD_INSERT_LIBRARIES=str(BUILD / "count.dylib")); total = sum(int(t.ask("read").split()[0]) for _ in range(10))
        calls = {n: (int(c), int(ns)) for n, c, ns in (l.split() for l in t.end().splitlines())}; counts[who] = {n: c for n, (c, _) in calls.items()}
        inside = sum(ns for _, ns in calls.values()); say(f"| {who} | {', '.join(f'{c} {n}' for n, (c, _) in calls.items() if c)} | {inside / 1e6:.1f} | {(total - inside) / 1e6:.2f} | {(total - inside) / total:.1%} |")
    raw("read-calls.json", counts)
    if counts["swift"]["CopyMultipleAttributeValues"] == 0 or len({c["CopyMultipleAttributeValues"] for c in counts.values()}) != 1 or len({c["CopyAttributeValue"] for c in counts.values()}) != 1: raise SystemExit(f"not the same calls: {counts}")
    # Warm: four readers stay up, and each round has one read by each, in another order each time.
    tools = {w: Tool(w, pid) for w in READERS}; warm = {w: [] for w in READERS}; rng = random.Random(7); hashes = set()
    for w in tools: tools[w].ask("read"); tools[w].ask("read")
    for _ in range(200):
        for w in rng.sample(list(tools), 4): wall, cpu, h, *_ = tools[w].ask("read").split(); warm[w].append((int(wall), int(cpu))); hashes.add(h)
    for t in tools.values(): t.end()
    raw("read-warm.json", warm)
    if len(hashes) != 1: raise SystemExit("a warm read differed")
    compare("Warm: 200 reads each, one app, order shuffled each round", "ms", {w: [x[0] for x in v] for w, v in warm.items()})
    compare("Warm: the reader's own processor time", "ms", {w: [x[1] for x in v] for w, v in warm.items()})
    # In a row: no other reader runs in between.
    row = {w: [] for w in READERS}
    for _ in range(10):
        for w in rng.sample(list(READERS), 4):
            t = Tool(w, pid); t.ask("read"); t.ask("read"); row[w] += [int(t.ask("read").split()[0]) for _ in range(20)]; t.end()
    raw("read-in-a-row.json", row); compare("Warm: 200 reads each, in runs of 20", "ms", row)
    # Cold reader: a new process each time.
    cold = {w: [] for w in READERS}; whole = {w: [] for w in READERS}
    for _ in range(100):
        for w in rng.sample(list(READERS), 4): a = time.perf_counter_ns(); t = Tool(w, pid); cold[w].append(int(t.ask("read").split()[0])); whole[w].append(time.perf_counter_ns() - a); t.end()
    raw("read-cold.json", {"read": cold, "start and read": whole})
    compare("Cold reader: the first read of a new process, 100 each", "ms", cold); compare("Cold reader: starting the process and reading, 100 each", "ms", whole)
    # Cold app: nobody has read this copy of it before.
    fresh = {w: [] for w in READERS}
    for _ in range(25):
        for w in rng.sample(list(READERS), 4):
            one, _ = app("HandOrders"); time.sleep(.5); t = Tool(w, one); fresh[w].append(int(t.ask("read").split()[0])); t.end(); os.kill(one, 9)
    raw("read-cold-app.json", fresh); compare("Cold app: the first read of a new copy of the app, 25 each", "ms", fresh)

def act():
    pid, state = app("HandEntry"); time.sleep(1); rng = random.Random(3); two = ("swift", "rust")
    ears = Tool("rust", pid); ready = ears.ask("listen app idle AXMenuOpened,AXMenuClosed,AXMenuItemSelected")
    tools = {w: Tool(w, pid) for w in two}; got = {w: [] for w in two}; want = []
    for i in range(101):
        for w in rng.sample(two, 2):
            name = f"{w}{i}"; r = list(map(int, tools[w].ask(f"contact {name}").split())); want.append(f"{name}|{name}@example.com|Support"); end = time.time() + 5
            while json.loads(state.read_text())["contacts"] != want:
                if time.time() > end: raise SystemExit(f"the app has {json.loads(state.read_text())['contacts'][-2:]}, not {name}")
                time.sleep(.02)
            if i: got[w].append(r)  # the first is warming up
    for t in tools.values(): t.end()
    ears.send("stop"); events = [l.split("\t") for l in ears.until_dot()]; ears.end(); raw("act.json", {"parts": ["set two fields", "choose", "press", "press to event", "menu seen", "menu gone"], "runs": got, "menu events": events})
    say(f"The app's own record has all {len(want)} contacts, each right, half of them from Rust.")
    for i, part in enumerate(["Set two fields and read them back", "Choose from a menu, until it has gone", "Press a button"]): compare(part + ", 100 each", "ms", {w: [r[i] for r in got[w]] for w in two})
    for w in two: say(f"\n{w}: heard the change event after the press {sum(r[3] >= 0 for r in got[w])} of 100 times, median {statistics.median(r[3] for r in got[w]) / 1e6:.1f} ms (the app itself waits 250 ms).")
    say(f"\nMenu events: {ready}. " + ", ".join(f"{sum(e[1] == n for e in events)} {n}" for n in ("AXMenuOpened", "AXMenuClosed", "AXMenuItemSelected")) + f", from {len(want)} choices.")
    shut = [int(e[0]) for e in events if e[1] == "AXMenuClosed"]; gone = [r[5] for v in got.values() for r in v]
    lag = [min((s - g for s in shut), key=abs) / 1e6 for g in gone if shut]
    if lag: say(f"AXMenuClosed came {p(lag, .5):+.1f} ms from when the menu was seen to be gone (5% before {p(lag, .05):+.1f}, 5% after {p(lag, .95):+.1f}).")

def table(name, changes, ears):
    """changes: [(kind, ns)] in order. ears: {listener: [[ns, event, role, label]]}. An event belongs to the last change before it."""
    raw(f"events-{name}.json", {"changes": changes, "events": ears}); changes.sort(key=lambda c: c[1]); kinds = list(dict.fromkeys(k for k, _ in changes))
    say(f"\n### {name}\n\nFor each listener: changes that sent an event, the first event's median and slowest 5%, and which events.\n\n| change | " + " | ".join(ears) + " |\n|---|" + "---|" * len(ears))
    import bisect
    at = [t for _, t in changes]; got = {e: [[] for _ in changes] for e in ears}; early = {}
    for e, events in ears.items():
        for ns, event, role, *_ in events:
            i = bisect.bisect_right(at, int(ns)) - 1
            if i < 0: early[e] = early.get(e, 0) + 1
            else: got[e][i].append((int(ns) - at[i], f"{event[2:]} {role[2:].lower()}".strip()))
    for k in kinds:
        mine = [i for i, c in enumerate(changes) if c[0] == k]; cells = []
        for e in ears:
            here = [got[e][i] for i in mine]; first = [min(x)[0] / 1e6 for x in here if x]; names = {}
            for x in here:
                for n in {n for _, n in x}: names[n] = names.get(n, 0) + 1
            if len(mine) > 100: cells.append(f"{sum(map(len, here))} events for {len(mine)}, {', '.join(f'{sum(n == m for x in here for _, m in x)} {n}' for n in names)}")
            else: cells.append(f"{len(first)}/{len(mine)}" + (f", {p(first, .5):.1f}, {p(first, .95):.1f} ms: " + ", ".join(f"{n}" + (f" ({c})" if c < len(mine) else "") for n, c in sorted(names.items(), key=lambda x: -x[1])[:5]) if first else ": **none**"))
        say(f"| {k} | " + " | ".join(cells) + " |")
    if early: say(f"\nEvents before the first change: {early}")

def hear(pid, how):
    ears = {}
    for title, (who, to, load) in how.items(): ears[title] = Tool(who, pid); say(f"- {title}: {ears[title].ask(f'listen {to} {load} ' + ','.join(NAMES))}")
    return ears
def heard(ears):
    for t in ears.values(): t.send("stop")
    out = {n: [l.split("\t") for l in t.until_dot()] for n, t in ears.items()}
    for t in ears.values(): t.p.kill()
    return out
QUIET = {"Rust, on the app": ("rust", "app", "idle"), "Swift, on the app": ("swift", "app", "idle"), "Rust, on each element": ("rust", "each", "idle")}
def events():
    say("## Change events")
    for kind, how in (("appkit", QUIET), ("swiftui", QUIET), ("appkit", {"Rust, reading all the while": ("rust", "app", "busy"), "Swift, on the app": ("swift", "app", "idle")})):
        a = subprocess.Popen([BUILD / "changes", kind], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); a.stdout.readline(); time.sleep(1)
        name = kind + (" while being read" if how is not QUIET else ""); say(f"\n#### Listening to {name}\n"); 
        t = Tool("rust", a.pid); t.send("text"); (OUT / f"events-{kind}-text.txt").write_text("\n".join(t.until_dot())); t.end()
        ears = hear(a.pid, how); time.sleep(1); a.stdin.write("go\n"); a.stdin.flush(); changes = []
        for l in iter(a.stdout.readline, "done\n"):
            if not l: raise SystemExit(f"{kind} died")
            k, ns = l.split("\t"); changes.append((k, int(ns)))
        table(name, changes, heard(ears)); a.kill()
    chrome()

def chrome():
    ready, go, log = threading.Event(), threading.Event(), []
    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a): pass
        def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write((ROOT / "spike/apps/page.html").read_bytes())
        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length") or 0)); ready.set()
            if self.path == "/go": go.wait(120)
            if self.path == "/log": log.append(json.loads(body))
            self.send_response(204); self.end_headers()
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
    profile = tempfile.mkdtemp(prefix="spike-chrome-")
    subprocess.run(["open", "-g", "-n", "-a", "/Applications/Google Chrome.app", "--args", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync", f"http://127.0.0.1:{server.server_port}/"], check=True)
    if not ready.wait(60): raise SystemExit("Chrome didn't open the page")
    pid = next(int(l.split()[0]) for l in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines() if profile in l and "/MacOS/Google Chrome " in l)
    t = Tool("rust", pid); t.ask("wake"); end = time.time() + 20
    while True:
        t.send("text"); text = t.until_dot()
        if any("Changes page" in l for l in text) and any("Far 0" in l for l in text): break
        if time.time() > end: raise SystemExit("no page in " + "\n".join(text))
        time.sleep(.2)
    t.end(); (OUT / "events-chrome-text.txt").write_text("\n".join(text)); say("\n#### Listening to Chrome\n"); time.sleep(1); ears = hear(pid, QUIET); time.sleep(1); go.set(); end = time.time() + 240
    while not log:
        if time.time() > end: raise SystemExit("the page didn't finish")
        time.sleep(.1)
    say(f"- the page was {log[0]['hidden']} at the end; its clock has whole milliseconds"); table("chrome", [(k, ms * 1_000_000) for k, ms in log[0]["log"]], heard(ears)); subprocess.run(["pkill", "-f", profile])

libproc = ctypes.CDLL("/usr/lib/libproc.dylib")
def footprint(pid):
    buf = (ctypes.c_uint64 * 40)()  # rusage_info_v0: a 16-byte UUID, then 64-bit fields; ri_phys_footprint is the eighth
    if libproc.proc_pid_rusage(pid, 0, ctypes.byref(buf)): raise OSError(f"no usage for {pid}")
    return buf[2 + 7]
def memory():
    reads = int(sys.argv[2]) if len(sys.argv) > 2 else 10_000; result = {}
    def one(who):
        pid, _ = app("HandOrders"); t = Tool(who, pid); t.ask("loop 10"); rows = [(0, footprint(t.p.pid), footprint(pid), 0)]
        for n in range(100, reads + 1, 100): ns = int(t.ask("loop 100")); rows.append((n, footprint(t.p.pid), footprint(pid), ns / 100))
        leaks = subprocess.run(["sudo", "leaks", str(t.p.pid)], capture_output=True, text=True); result[who] = {"rows": rows, "leaks": next((l.split(": ", 1)[1] for l in leaks.stdout.splitlines() if "leaks for" in l), leaks.stderr[-200:])}; t.end()
    apart = []
    for who in ("swift", "rust"): apart.append(threading.Thread(target=one, args=(who,))); apart[-1].start(); time.sleep(3)
    for t in apart: t.join()
    raw("memory.json", result)
    if len(result) != 2: raise SystemExit("one didn't finish")
    say(f"## Memory over {reads} reads of the 60 rows\n\nThe system's own figure (`phys_footprint`), in KB, each reader with its own copy of the app, side by side.\n\n| | after 10 | {reads // 10} | {reads // 2} | {reads} | bytes per read over the last half | median ms per read | `leaks` | the app itself, start and end |\n|---|---|---|---|---|---|---|---|---|")
    for who, r in result.items():
        rows = r["rows"]; at = {n: f for n, f, *_ in rows}; half = [(n, f) for n, f, *_ in rows if n >= reads // 2]
        slope = statistics.linear_regression([n for n, _ in half], [f for _, f in half]).slope
        say(f"| {who} | {at[0] / 1024:.0f} | {at[reads // 10] / 1024:.0f} | {at[reads // 2] / 1024:.0f} | {at[reads] / 1024:.0f} | {slope:.1f} | {statistics.median(x[3] for x in rows[1:]) / 1e6:.1f} | {r['leaks']} | {rows[0][2] / 1024:.0f}, {rows[-1][2] / 1024:.0f} |")

{"read": read, "act": act, "events": events, "memory": memory}[sys.argv[1]]()
