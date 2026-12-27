"""Rust against the Swift prototype at reading, acting and hearing about changes. Opens windows: hosted Macs only.
measure.py read | act | events | memory, or fresh | set | chrome. Each part stops at its budget with what it has; every wait has a limit and says what it waited for.
Raw data is saved to bench/out/ as it comes, and judge.py says what it means."""
import contextlib, ctypes, http.server, json, os, pathlib, queue, random, subprocess, sys, tempfile, threading, time
import judge
if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("opens windows; runs only on GitHub's hosted machines")
ROOT = pathlib.Path(__file__).resolve().parent.parent; BUILD = ROOT / "build"; OUT = ROOT / "bench/out"; OUT.mkdir(parents=True, exist_ok=True); BEGAN = time.time()
READERS = {"swift": "spike-swift", "swift again": "spike-swift", "rust": "spike-rust", "rust raw": "spike-rust-raw"}; ALSO = {"hands": "spike-hands"}; TWO = ("swift", "rust")
MAIN = "AXValueChanged AXTitleChanged AXUIElementDestroyed AXCreated AXLayoutChanged AXSelectedChildrenChanged AXSelectedRowsChanged AXRowCountChanged AXFocusedUIElementChanged".split()
NAMES = MAIN + """AXSelectedCellsChanged AXSelectedTextChanged AXFocusedWindowChanged AXMainWindowChanged AXWindowCreated AXSheetCreated AXWindowMoved AXWindowResized AXMoved AXResized
AXMenuOpened AXMenuClosed AXMenuItemSelected AXAnnouncementRequested AXElementBusyChanged AXExpandedChanged AXRowExpanded AXRowCollapsed AXLiveRegionCreated AXLiveRegionChanged AXLoadComplete""".split()

def progress(s): print(f"[{time.time() - BEGAN:5.1f} s] {s}", flush=True)
def report(s):
    print(s, flush=True)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f: f.write(s + "\n")
def save(name, data): (OUT / f"{name}.json").write_text(json.dumps(data))
@contextlib.contextmanager
def saving(name, data):
    """Whatever happens, what there is gets saved and judged."""
    try: yield
    finally: save(name, data); report(judge.show(name, data))
def rounds(seconds, most=10**9, what=""):
    end, said, n = time.time() + seconds, time.time(), 0
    while n < most and time.time() < end:
        yield n
        n += 1
        if time.time() - said > 10: said = time.time(); progress(f"{what}: {n} rounds")
    progress(f"{what}: stopped after {n} rounds")
class Stuck(SystemExit): pass
def look_at(*pids):
    """Where a stuck program is, for whoever reads the log."""
    for pid in pids:
        with contextlib.suppress(Exception): subprocess.run(["sudo", "sample", str(pid), "1", "-file", str(OUT / f"stuck-{pid}.txt")], capture_output=True, timeout=20)
def run(*a, limit=20):
    try: return subprocess.run(list(map(str, a)), capture_output=True, text=True, timeout=limit).stdout
    except subprocess.TimeoutExpired: raise Stuck(f"waited {limit} s for `{' '.join(map(str, a))}`")
def wait(what, seconds, ready):
    end = time.time() + seconds
    while not (got := ready()):
        if time.time() > end: raise Stuck(f"waited {seconds} s for {what}")
        time.sleep(.02)
    return got
class Lines:
    """A program's output, read with a limit."""
    def __init__(self, who, args, env=None):
        self.who, self.q = who, queue.Queue(); self.p = subprocess.Popen(list(map(str, args)), stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE if env else None, text=True, env={**os.environ, **(env or {})})
        def pump():
            for l in self.p.stdout: self.q.put(l.rstrip("\n"))
            self.q.put(None)
        threading.Thread(target=pump, daemon=True).start(); self.asked = "start"
    def send(self, line): self.asked = line[:40]; self.p.stdin.write(line + "\n"); self.p.stdin.flush()
    def line(self, limit=15):
        try: l = self.q.get(timeout=limit)
        except queue.Empty: look_at(self.p.pid, *([self.app] if hasattr(self, "app") else [])); raise Stuck(f"waited {limit} s for {self.who} to answer `{self.asked}`")
        if l is None: raise Stuck(f"{self.who} died on `{self.asked}`")
        return l
    def ask(self, line, limit=15): self.send(line); return self.line(limit)
    def until(self, last, limit=30): return list(iter(lambda: self.line(limit), last))
    def end(self):
        self.p.stdin.close()
        try: self.p.wait(10)
        except subprocess.TimeoutExpired: self.p.kill(); raise Stuck(f"waited 10 s for {self.who} to quit")
        return self.p.stderr.read() if self.p.stderr else ""
class Tool(Lines):
    def __init__(self, which, pid, **env): super().__init__(which, [BUILD / {**READERS, **ALSO}[which], pid], env); self.app = pid
def pids(name): return set(map(int, run("pgrep", "-x", name).split()))
def app(name):
    """Opens another copy of a test app behind everything, and waits until it can be read."""
    state, was = OUT / f"{name}-{time.time_ns()}.state", pids(name); run("open", "-g", "-n", BUILD / f"{name}.app", "--args", state)
    wait(f"{name} to open", 20, state.exists); return wait(f"{name}'s process", 5, lambda: pids(name) - was).pop(), state

def read():
    pid, _ = app("HandOrders"); time.sleep(1); rng = random.Random(7); texts, counts = {}, {}
    for w in READERS: t = Tool(w, pid); t.send("text"); texts[w] = t.until("."); t.end()
    (OUT / "read-texts.txt").write_text("\n\n".join(f"{w}\n" + "\n".join(t) for w, t in texts.items()))
    if len(set(map(tuple, texts.values()))) != 1 or sum("[e" in l and "] row " in l for l in texts["swift"]) != 60: raise SystemExit("they read different things, or not 60 rows: see read-texts.txt")
    report(f"## Reading\n\nAll four read the same {len(texts['swift'])} lines, 60 rows among them.")
    with saving("calls", counts):
        for w in ("swift", "rust", "rust raw"):
            t = Tool(w, pid, DYLD_INSERT_LIBRARIES=str(BUILD / "count.dylib")); total = sum(int(t.ask("read").split()[0]) for _ in range(5))
            counts[w] = {"reads": 5, "total": total, "calls": {n: (int(c), int(ns)) for n, c, ns in (l.split() for l in t.end().splitlines() if len(l.split()) == 3)}}
    kinds = [{n: c for n, (c, _) in v["calls"].items() if n.startswith("Copy")} for v in counts.values()]
    if not kinds[0].get("CopyMultipleAttributeValues") or any(k != kinds[0] for k in kinds): raise SystemExit(f"not the same calls: {kinds}")
    d = {"warm": {w: [] for w in TWO}, "processor": {w: [] for w in TWO}, "control": {w: [] for w in READERS}, "cold": {w: [] for w in TWO}, "cold app": {w: [] for w in TWO}}; hashes = set()
    with saving("read", d):
        tools = {w: Tool(w, pid) for w in READERS}
        for t in tools.values(): t.ask("read"); t.ask("read")
        def warm(seconds, most):
            for _ in rounds(seconds, most, "warm"):
                for w in rng.sample(TWO, 2): ns, cpu, h, *_ = tools[w].ask("read").split(); d["warm"][w].append(int(ns)); d["processor"][w].append(int(cpu)); hashes.add(h)
        warm(65, 200)
        for _ in rounds(20, 50, "control"):
            for w in rng.sample(list(READERS), 4): d["control"][w].append(int(tools[w].ask("read").split()[0]))
        for _ in rounds(12, 50, "cold reader"):
            for w in rng.sample(TWO, 2): t = Tool(w, pid); d["cold"][w].append(int(t.ask("read").split()[0])); t.end()
        for _ in rounds(15, 15, "cold app"):
            for w in rng.sample(TWO, 2): one, _ = app("HandOrders"); time.sleep(.3); t = Tool(w, one); d["cold app"][w].append(int(t.ask("read").split()[0])); t.end(); os.kill(one, 9)
        unsure = lambda: "open" in [judge.verdict(*judge.ratio(d["warm"]["rust"], d["warm"]["swift"], q)[1:]) for q in (.5, .95)]
        for _ in range(2):
            if not unsure(): break
            progress("the interval still includes both answers: going on"); warm(30, 10**9)
        for t in tools.values(): t.end()
        if len(hashes) != 1: raise SystemExit("a warm read differed")

def fresh():
    """The test app grows and slows with every read, whoever reads. So here nobody reads one copy of it more than 6 times, and both read the same copies."""
    rng = random.Random(11); d = {"fresh": {w: [] for w in TWO}, "app": []}
    with saving("fresh", d):
        for i in rounds(330, 40, "copies of the app"):
            pid, _ = app("HandOrders"); time.sleep(.3); tools = {w: Tool(w, pid) for w in TWO}; before = footprint(pid); hashes = set()
            for n in range(6):
                for w in rng.sample(TWO, 2):
                    ns, _, h, *_ = tools[w].ask("read").split(); hashes.add(h)
                    if n: d["fresh"][w].append(int(ns))  # the first is warming up
            d["app"].append((before, footprint(pid)))
            for t in tools.values(): t.end()
            os.kill(pid, 9)
            if len(hashes) != 1: raise SystemExit("they read different things")

def cost():
    """What each question costs. The app slows down as it is asked, so each copy is asked once and in another order."""
    d = {"cost": []}
    try:
        for i in rounds(100, 12, "copies of the app"):
            pid, _ = app("HandOrders"); time.sleep(.5); t = Tool("rust", pid); t.send(f"cost {i + 1}")
            d["cost"].append([l.split("\t") for l in t.until(".", 60)]); t.end(); os.kill(pid, 9)
    finally: save("cost", d)

def tree():
    """The whole window in one question, against asking one thing after another. A fresh copy each time, in another order."""
    d = {"tree": []}; rng = random.Random(5)
    try:
        for i in rounds(100, 8, "rounds of the four ways"):
            for how in rng.sample(["walk", "window", "plain", "rows"], 4):
                pid, _ = app("HandOrders"); time.sleep(.5); t = Tool("rust", pid); t.send(f"tree {how}")
                lines = t.until(".", 60); d["tree"].append([l for l in lines if i == 0 or not l.startswith("shape")])
                print("\n".join(lines[:2]), flush=True); t.end(); os.kill(pid, 9)
    finally: save("tree", d)

def phases(what, pid):
    """Where the time of a read goes, by what the hands say as they go."""
    r = subprocess.run([str(BUILD / "spike-hands"), str(pid)], input="read\n" * 60, capture_output=True, text=True, env=os.environ | {"THIRDHAND_TRACE": "1"}, timeout=60)
    gaps, last = {}, None
    for l in r.stderr.splitlines():
        at, _, said = l.partition(" ")
        try: at = float(at)
        except ValueError: continue
        if last and said != "to read": gaps.setdefault(said, []).append((at - last) * 1e3)
        last = at
    for said, ms in gaps.items(): print(f"{what:6} until “{said}”: n={len(ms)} median {sorted(ms)[len(ms)//2]:.2f} ms", flush=True)

def hands(what):
    """The finished hands against the prototype's own reader. A list slows down as it is read, so each reader has fresh copies of it."""
    d = {"what": what, "ns": {}, "counts": {}}; rng = random.Random(3); both = ("swift", "hands")
    def note(w, kind, answer): ns, _, _, n, *_ = answer.split(); d["ns"].setdefault(f"{w} {kind}", []).append(int(ns)); d["counts"].setdefault(w, set()).add(n)
    def texts(pid, tools): (OUT / f"hands-{what}-text.txt").write_text("\n\n".join(f"{w}\n" + "\n".join((t.send("text"), t.until("."))[1]) for w, t in tools.items()))
    def in_turn(pid):
        tools = {w: Tool(w, pid) for w in both}
        for w in rng.sample(both, 2): note(w, "first", tools[w].ask("read"))
        texts(pid, tools)
        for i in rounds(50, 60, f"reads of the {what}"):
            for w in rng.sample(both, 2): note(w, "read", tools[w].ask("read"))
            note("hands", "near", tools["hands"].ask("near"))
        t = tools["hands"]; t.send("text"); t.until("."); t.end(); tools["swift"].end()
        phases(what, pid)
        # A new one asks each thing by itself the first time, and all in one question the second.
        t = Tool("hands", pid); same = [(t.send("text"), t.until("."))[1] for _ in range(2)]; t.end()
        print(what, "asked singly and whole:", "the same" if same[0] == same[1] else f"DIFFERENT {[l for l in zip(*same) if l[0] != l[1]][:8]} {list(map(len, same))}", flush=True)
    long = OUT / "long.html"; long.write_text("<!doctype html><title>Hand Store</title><h1>Description</h1>" + "".join(f"<p>Line {i} <a href='#{i}'>Link {i}</a> <input aria-label='Box {i}'></p>" for i in range(200)) + "<input type=password aria-label=Pin value=hunter2>")
    try:
        if what == "list":
            for i in rounds(100, 14, "pairs of copies"):
                for w in rng.sample(both, 2):
                    pid, _ = app("HandOrders"); time.sleep(.5); t = Tool(w, pid)
                    for n in ("first", "second", "third"): note(w, n, t.ask("read"))
                    if w == "hands": note(w, "near", t.ask("near"))
                    if not i: texts(pid, {w: t}); (OUT / f"hands-{what}-text.txt").rename(OUT / f"hands-{what}-{w}.txt")
                    t.end(); os.kill(pid, 9)
        elif what == "form": pid, _ = app("HandEntry"); time.sleep(1); in_turn(pid); os.kill(pid, 9)
        else: chrome(1, "bench/web/page.html" if what == "page" else long, in_turn)
    finally:
        d["counts"] = {w: sorted(c) for w, c in d["counts"].items()}; save(f"hands-{what}", d)
        for k, v in sorted(d["ns"].items()):
            v = sorted(v); print(f"{what:6} {k:13} n={len(v):3} median {v[len(v)//2]/1e6:7.1f} ms  slowest 5% from {v[int(len(v)*.95)]/1e6:7.1f}", flush=True)
        print(what, "lines", d["counts"], flush=True)

def one_question():
    """The testing page, a long page and a form in one question, with the call's own limits, against one thing after another."""
    d = {}; rng = random.Random(9)
    def ways(what):
        def go(pid):
            t = Tool("rust", pid); d[what] = {}
            for i in rounds(25, 12, what):
                for how in rng.sample(["walk", "plain", "errors", "depth3", "depth6", "most20"], 6):
                    t.send(f"tree {how}"); lines = t.until(".", 60)
                    for l in lines[:2]: d[what].setdefault(how, []).append(l.split("\t")[1:])
                    if not i: (OUT / f"one-{what}-{how}.txt").write_text("\n".join(l[6:] for l in lines[2:]))
            t.end()
            for how, rows in d[what].items():
                ms = sorted(int(r[0]) / 1e6 for r in rows); print(f"{what:6} {how:7} median {ms[len(ms)//2]:8.1f} ms  most {ms[-1]:8.1f}  things {sorted({r[1] for r in rows})[:4]} {sorted({r[3] for r in rows})}", flush=True)
        return go
    long = OUT / "long.html"; long.write_text("<!doctype html><title>Hand Store</title><h1>Description</h1>" + "".join(f"<p>Line {i} <a href='#{i}'>Link {i}</a> <input aria-label='Box {i}'></p>" for i in range(700)) + "<input type=password value=hunter2>")
    try:
        chrome(1, "bench/web/page.html", ways("page")); chrome(1, long, ways("long"))
        pid, _ = app("HandEntry"); time.sleep(1); ways("form")(pid); os.kill(pid, 9)
    finally: save("one", d)

def fields():
    rng = random.Random(13); d = {w: [] for w in TWO}
    with saving("set", d):
        end = time.time() + 60; n = 0
        while time.time() < end and n < 400:
            pid, _ = app("HandEntry"); time.sleep(.3); tools = {w: Tool(w, pid) for w in TWO}
            for i in range(21):
                for w in rng.sample(TWO, 2):
                    ns = int(tools[w].ask(f"set {w}{i}"))
                    if i: d[w].append(ns)
            n += 20; progress(f"set: {n} rounds")
            for t in tools.values(): t.end()
            os.kill(pid, 9)

def act():
    pid, state = app("HandEntry"); time.sleep(1); rng = random.Random(3); want = []; ears = Tool("rust", pid); ears.ask("listen app idle AXMenuOpened,AXMenuClosed,AXMenuItemSelected")
    d = {"parts": ["set two fields", "choose", "press", "press to event", "menu seen", "menu gone"], "runs": {w: [] for w in TWO}, "menu events": [], "choices": 0}; tools = {w: Tool(w, pid) for w in TWO}; report("## Acting")
    with saving("act", d):
        try:
            for i in rounds(105, 100, "contacts"):
                for w in rng.sample(TWO, 2):
                    name = f"{w}{i}"; r = list(map(int, tools[w].ask(f"contact {name}").split())); want.append(f"{name}|{name}@example.com|Support"); d["choices"] += 1
                    wait(f"the app's own record to have {name}", 5, lambda: json.loads(state.read_text())["contacts"] == want)
                    if i: d["runs"][w].append(r)  # the first is warming up
            report(f"The app's own record has all {len(want)} contacts, each right, half of them from Rust.")
        finally: ears.send("stop"); d["menu events"] = [l.split("\t") for l in ears.until(".")]
    for t in tools.values(): t.end()

QUIET = {"Rust, on the app": ("rust", "app", "idle", NAMES), "Swift, on the app": ("swift", "app", "idle", NAMES), "Rust, on each element": ("rust", "each", "idle", MAIN)}
BUSY = {"Rust, reading all the while": ("rust", "app", "busy", NAMES), "Swift, on the app": ("swift", "app", "idle", NAMES)}
@contextlib.contextmanager
def hearing(name, pid, how, changes):
    ears, d = {}, {"changes": changes, "events": {}}
    for title, (who, to, load, names) in how.items(): ears[title] = Tool(who, pid); print(f"- {title}: {ears[title].ask(f'listen {to} {load} ' + ','.join(names), 40)}", flush=True)
    time.sleep(.5)
    with saving(f"events-{name}", d):
        try: yield
        finally:
            for t in ears.values(): t.send("stop")
            for title, t in ears.items(): d["events"][title] = [l.split("\t") for l in t.until(".", 40)]; t.p.kill()
            progress(f"{name}: " + ", ".join(f"{len(v)} events {k}" for k, v in d["events"].items()))
def events():
    report("## Change events"); failed = []
    for name, kind, how, seconds in (("appkit", "appkit", QUIET, 32), ("swiftui", "swiftui", QUIET, 32), ("chrome", "", QUIET, 32), ("appkit-while-read", "appkit", BUSY, 20)):
        progress(f"listening to {name}")
        try: chrome(seconds) if name == "chrome" else native(name, kind, how, seconds)
        except SystemExit as e: failed.append(f"{name}: {e}"); report(f"\n**{name} failed: {e}**")
    if failed: raise SystemExit("; ".join(failed))
def only_chrome(): report("## Change events in Chrome"); progress("listening to chrome"); chrome(32)
def native(name, kind, how, seconds):
    a = Lines(f"changes {kind}", [BUILD / "changes", kind]); a.line(20); time.sleep(.5); changes = []
    try:
        t = Tool("rust", a.p.pid); t.send("text"); (OUT / f"events-{name}-text.txt").write_text("\n".join(t.until("."))); t.end()
        with hearing(name, a.p.pid, how, changes): a.send(str(seconds)); changes += [(k, int(ns)) for k, ns in (l.split("\t") for l in [a.line(seconds + 30), *a.until("done")])]
    finally: a.p.kill()
def chrome(seconds, page_file="spike/apps/page.html", instead=None):
    ready, go, log, served = threading.Event(), threading.Event(), [], threading.Event()
    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a): pass
        def answer(self, body): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(body)
        def do_GET(self): served.set(); self.answer((ROOT / page_file).read_bytes())
        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length") or 0)); ready.set()
            if self.path == "/go": go.wait(90)
            if self.path == "/log": log.append(json.loads(body))
            self.answer(str(seconds).encode())
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); profile = tempfile.mkdtemp(prefix="spike-chrome-")
    try:
        run("open", "-g", "-n", "-a", "/Applications/Google Chrome.app", "--args", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync", f"http://127.0.0.1:{server.server_port}/")
        wait("Chrome to open the page", 45, lambda: ready.is_set() or instead and served.is_set()); pid = next(int(l.split()[0]) for l in run("ps", "-axo", "pid=,command=").splitlines() if profile in l and "/MacOS/Google Chrome " in l)
        t = Tool("rust", pid); t.ask("wake"); text = []
        if instead:
            def shown(): t.send("text"); text[:] = t.until("."); return any("Hand Store" in l for l in text) and any("Description" in l for l in text)
            wait("Chrome to show the page", 20, shown); t.end(); return instead(pid)
        def page(): t.send("text"); text[:] = t.until("."); return any("Changes page" in l for l in text) and any("Far 0" in l for l in text)
        try: wait("Chrome to show its page to Accessibility", 20, page)
        finally: (OUT / "events-chrome-text.txt").write_text("\n".join(text))
        t.end(); changes = []
        with hearing("chrome", pid, QUIET, changes): go.set(); wait("the page to finish its changes", seconds + 40, lambda: log); changes += [(k, ms * 1_000_000) for k, ms in log[0]["log"]]
        report(f"\nThe page was {log[0]['hidden']} at the end; its clock has whole milliseconds.")
    finally: run("pkill", "-f", profile)

libproc = ctypes.CDLL("/usr/lib/libproc.dylib")
def footprint(pid):
    buf = (ctypes.c_uint64 * 40)()  # rusage_info_v0: a 16-byte UUID, then 64-bit fields; ri_phys_footprint is the eighth
    if libproc.proc_pid_rusage(pid, 0, ctypes.byref(buf)): raise OSError(f"no usage for {pid}")
    return buf[2 + 7]
def memory():
    report("## Memory\n\nEach reader has its own copy of HandEntry, side by side, and is sampled every 50 reads: live heap from its own allocator, footprint from the system."); d, bad = {w: {"rows": []} for w in TWO}, []
    def one(w, pid):
        try:
            t = Tool(w, pid); rows, end = d[w]["rows"], time.time() + 150; ns = int(t.ask("loop 50", 30)); n = 50; said = 0
            while n <= 10000 and time.time() < end:
                rows.append((n, footprint(t.p.pid), int(t.ask("heap")), footprint(pid), ns / 50)); ns = int(t.ask("loop 50", 30)); n += 50
                if time.time() - said > 15: said = time.time(); progress(f"{w}: {n} reads, {rows[-1][2] / 1024:.0f} KB live"); save("memory", d)
            leaks = run("sudo", "leaks", t.p.pid, limit=40); d[w]["leaks"] = next((l.split(": ", 1)[1] for l in leaks.splitlines() if "leaks for" in l), "no answer"); (OUT / f"leaks-{w}.txt").write_text(leaks); t.end()
        except BaseException as e: bad.append(f"{w}: {e}")
    with saving("memory", d):
        apart = [threading.Thread(target=one, args=(w, app("HandEntry")[0])) for w in TWO]
        for t in apart: t.start()
        for t in apart: t.join()
    if bad: raise SystemExit("; ".join(bad))

{"read": read, "act": act, "events": events, "memory": memory, "fresh": fresh, "set": fields, "chrome": only_chrome, "cost": cost, "tree": tree, "one": one_question, "hands-list": lambda: hands("list"), "hands-form": lambda: hands("form"), "hands-page": lambda: hands("page"), "hands-long": lambda: hands("long")}[sys.argv[1]](); progress("finished")
