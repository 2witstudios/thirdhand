"""A small MCP client for thirdhand, for tests and benchmarks."""
import ctypes, faulthandler, itertools, json, os, pathlib, subprocess, sys, threading, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; APP = ROOT / "build/thirdhand.app"; BIN = APP / "Contents/MacOS/thirdhand"
FIXTURE = ROOT / "build/HandFixture.app"; OUT = ROOT / "bench/out"; OUT.mkdir(exist_ok=True)

HOSTED = os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
if not (HOSTED or "--nobody-here" in sys.argv): sys.exit("this opens windows and can take the front. Run it on a hosted machine, through a workflow, or with --nobody-here")
faulthandler.enable() # a suite ended for taking too long says where it was
def picture(name):
    """The hosted screen as it is at a failure. Never of a screen someone uses."""
    if HOSTED and "PROOF_OUT" in os.environ and sys.platform == "darwin": subprocess.run(["screencapture", "-x", pathlib.Path(os.environ["PROOF_OUT"], "".join(ch if ch.isalnum() else "-" for ch in name)[:60] + ".png")])

_cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics").CGEventSourceSecondsSinceLastEventType
_cg.restype, _cg.argtypes = ctypes.c_double, [ctypes.c_int32, ctypes.c_uint32]
def quiet(seconds=5, patience=90):
    """Wait until nobody has touched the Mac for a while. False if they keep using it."""
    end = time.time() + patience
    while _cg(0, 0xFFFFFFFF) < seconds:
        if time.time() > end: return False
        time.sleep(.2)
    return True

_as = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices"); _paths = {}
def front_app():
    """The app in front, by path and process. Asked of macOS directly: starting `lsappinfo` for it took 40 ms, and missed short visits."""
    psn, pid = (ctypes.c_uint32 * 2)(), ctypes.c_int32()
    if _as.GetFrontProcess(psn) or _as.GetProcessPID(psn, ctypes.byref(pid)): return "none"
    p = pid.value
    if p not in _paths: _paths[p] = subprocess.run(["ps", "-o", "comm=", "-p", str(p)], capture_output=True, text=True).stdout.strip()
    return f"{_paths[p]} {p}"

class Watch:
    """Which app is in front, sampled about every 2 ms: `longest` is each app's longest stay in seconds, by path and process."""
    def __enter__(self): self.longest, self.samples, self.on = {}, 0, True; self.t = threading.Thread(target=self._run, daemon=True); self.t.start(); return self
    def __exit__(self, *_): self.on = False; self.t.join()
    def _run(self):
        was, since = None, 0
        while self.on:
            now = front_app()
            if now != was: was, since = now, time.time()
            self.longest[now] = max(self.longest.get(now, 0), time.time() - since); self.samples += 1; time.sleep(.002)
    def stay(self, name): return max([s for a, s in self.longest.items() if name in a], default=None)

def start(refuse_all=False):
    """Restart the background app. With refuse_all, every question to the person is answered no."""
    subprocess.run([BIN, "quit"], capture_output=True); time.sleep(.5)
    subprocess.run(["open", "-g", "-n", str(APP), "--args", "serve", *(["--refuse-all"] if refuse_all else [])]); time.sleep(.7)

class Client:
    def __init__(self, modern=True):
        self.modern, self.ids, self.lock = modern, itertools.count(1), threading.Lock()
        self.p = subprocess.Popen([BIN, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.answers, self.new = {}, threading.Condition(); threading.Thread(target=self._read, daemon=True).start()
    def _read(self):
        for l in self.p.stdout:
            m = json.loads(l)
            with self.new: self.answers[m["id"]] = m; self.new.notify_all()
    def post(self, method, params=None, version="2026-07-28"):
        i = next(self.ids); params = dict(params or {})
        if self.modern: params["_meta"] = {"io.modelcontextprotocol/protocolVersion": version, "io.modelcontextprotocol/clientInfo": {"name": "tests", "version": "0"}, "io.modelcontextprotocol/clientCapabilities": {}}
        self.raw({"jsonrpc": "2.0", "id": i, "method": method, "params": params}); return i
    def raw(self, m):
        with self.lock: self.p.stdin.write(json.dumps(m).encode() + b"\n"); self.p.stdin.flush()
    def wait(self, i, seconds=70):
        with self.new:
            if not self.new.wait_for(lambda: i in self.answers, seconds): return None
            return self.answers.pop(i)
    def ask(self, method, params=None, **k): return self.wait(self.post(method, params, **k))
    def tool(self, name, **args):
        """(worked, text, milliseconds)"""
        t = time.perf_counter(); r = self.ask("tools/call", {"name": name, "arguments": args})["result"]
        return not r["isError"], r["content"][0]["text"], round((time.perf_counter() - t) * 1000)
    def look(self, app="", **k): return self.tool("look", app=app, **k)
    def act(self, app, *steps): return self.tool("act", app=app, steps=[s if isinstance(s, dict) else dict(zip(("do", "target", "text"), s)) for s in steps])
    def close(self): self.p.stdin.close(); self.p.wait(5)
