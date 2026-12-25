"""A small MCP client for thirdhand, for tests and benchmarks."""
import itertools, json, pathlib, subprocess, threading, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; APP = ROOT / "build/thirdhand.app"; BIN = APP / "Contents/MacOS/thirdhand"
FIXTURE = ROOT / "build/HandFixture.app"; OUT = ROOT / "bench/out"; OUT.mkdir(exist_ok=True)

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
