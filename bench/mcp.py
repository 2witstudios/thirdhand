"""A small MCP client for thirdhand, for tests and benchmarks."""
import itertools, json, subprocess, threading, time
from here import BIN, OUT, Watch, listening, quiet, serve

def start(refuse_all=False):
    """Restart the background app. With refuse_all, every question to the person is answered no."""
    subprocess.run([BIN, "quit"], capture_output=True); wait_for(lambda: not listening(), "the background app didn't quit")
    # A client that comes before it listens would start one of its own, and that one asks the person.
    serve(*(["--refuse-all"] if refuse_all else [])); wait_for(listening, "the background app didn't start")

def wait_for(so, otherwise, seconds=15):
    end = time.monotonic() + seconds
    while not so():
        if time.monotonic() > end: raise SystemExit(otherwise)
        time.sleep(.05)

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
    def ask(self, method, params=None, seconds=70, **k): return self.wait(self.post(method, params, **k), seconds)
    def tool(self, name, **args):
        """(worked, text, milliseconds)"""
        t = time.perf_counter(); r = self.ask("tools/call", {"name": name, "arguments": args})["result"]
        return not r["isError"], r["content"][0]["text"], round((time.perf_counter() - t) * 1000)
    def look(self, app="", **k): return self.tool("look", app=app, **k)
    def act(self, app, *steps): return self.tool("act", app=app, steps=[s if isinstance(s, dict) else dict(zip(("do", "target", "text"), s)) for s in steps])
    def close(self):
        self.p.stdin.close()
        try: self.p.wait(5)
        finally: self.p.kill()  # one that doesn't end would keep whoever reads our output waiting
