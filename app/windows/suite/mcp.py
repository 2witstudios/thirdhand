"""A small MCP client for thirdhand. Two programs answer it: thirdhand itself, where whoever calls is a stranger and every
question is answered no, and the same for a caller at Full, whom nothing is asked about."""
import collections, itertools, json, re, subprocess, threading, time
from here import BIN, FULL, OUT, Watch, doing, picture, quiet, serve
program = BIN
more = []  # what else to start it with
# What the program that shows the questions says of itself, and gives back for the person.
CHAT = {"elicitation": {"form": {}}, "extensions": {"dev.purepoint/person-only": {}}}; BY = {"dev.purepoint/answered-by": "person"}
PERSON = {"yes": {"action": "accept", "content": {"allow": "once"}, "_meta": BY}, "no": {"action": "decline", "_meta": BY}}
ANSWER = OUT / "answer.txt"  # only with chat: "yes" in it answers the next question that is too long for one, and then it holds what was asked
HELD = OUT / "held.txt"  # when thirdhand kept apps from coming forward; only at Full
# Steps that were done and not confirmed: (what, why), and how often.
sent = collections.Counter()

def stop():
    """It answers `quit` before it has ended: one that is still ending would be taken for the next one."""
    for exe in (BIN, FULL):
        end = time.time() + 20
        while "wasn't running" not in subprocess.run([exe, "quit"], capture_output=True, text=True, encoding="utf8", errors="replace").stdout:
            # Or what comes next meets this one.
            if time.time() > end: raise RuntimeError(f"{exe} didn't end in 20 s after it was asked to")
            time.sleep(.05)
def start(full=False, asks=False, chat=False):
    """Restarts the background app, and gives a client of it."""
    global program; stop(); time.sleep(.3); ANSWER.unlink(missing_ok=True); program = FULL if full or asks or chat else BIN; serve(program, *(["--asks", "--held", HELD] if asks else ["--chat", "--answers", ANSWER] if chat else ["--held", HELD] if full else ["--refuse-all"]), *more); time.sleep(.5); return Client()
def not_confirmed():
    """What an agent was told isn't confirmed, for the list of where better evidence could come from."""
    for (step, why), n in sorted(sent.items()): print(f"sent  {n}x {step}: {why}")

class Client:
    def __init__(self, modern=True):
        self.modern, self.ids, self.lock = modern, itertools.count(1), threading.Lock()
        self.p = subprocess.Popen([program, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.caller, self.says, self.asked = None, "no", []  # only with chat: whose rules hold, what the person says, and what they were asked
        self.answers, self.new = {}, threading.Condition(); threading.Thread(target=self._read, daemon=True).start()
    def _read(self):
        for l in self.p.stdout:
            m = json.loads(l)
            with self.new: self.answers[m["id"]] = m; self.new.notify_all()
    def post(self, method, params=None, version="2026-07-28"):
        i = next(self.ids); params = dict(params or {})
        if self.modern: params["_meta"] = {"io.modelcontextprotocol/protocolVersion": version, "io.modelcontextprotocol/clientInfo": {"name": "tests", "version": "0"}, "io.modelcontextprotocol/clientCapabilities": CHAT if self.caller else {}, **({"dev.purepoint/caller": self.caller} if self.caller else {})}
        self.raw({"jsonrpc": "2.0", "id": i, "method": method, "params": params}); return i
    def raw(self, m):
        with self.lock: self.p.stdin.write(json.dumps(m).encode() + b"\n"); self.p.stdin.flush()
    def wait(self, i, seconds=70):
        with self.new:
            if not self.new.wait_for(lambda: i in self.answers, seconds): return None
            return self.answers.pop(i)
    def ask(self, method, params=None, seconds=70, **k): return self.wait(self.post(method, params, **k), seconds)
    def call(self, name, args, seconds=70):
        """(worked, text). An agent reads an error's words too: thirdhand can end while it works. None if no answer came."""
        r = self.ask("tools/call", {"name": name, "arguments": args}, seconds)
        if r is None: return None
        return (False, r["error"]["message"]) if "error" in r else (not r["result"]["isError"], r["result"]["content"][0]["text"])
    def tool(self, name, **args):
        """(worked, text, milliseconds)"""
        t = time.perf_counter(); call = {"name": name, "arguments": args}; doing(f"this call began: {name} {args}"); r = self.ask("tools/call", call)["result"]
        while r.get("resultType") == "input_required":
            of = r["inputRequests"]["allow"]["params"]; self.asked.append((of["message"], of["_meta"]["dev.purepoint/person-only"].get("rule"), of["requestedSchema"]["properties"]["allow"]["enum"]))
            r = self.ask("tools/call", {**call, "requestState": r["requestState"], "inputResponses": {"allow": PERSON[self.says]}})["result"]
        doing(f"this call ended: {name} {args}"); return not r["isError"], r["content"][0]["text"], round((time.perf_counter() - t) * 1000)
    def look(self, app="", **k): return self.tool("look", app=app, **k)
    def act(self, app, *steps):
        r = self.tool("act", app=app, steps=[s if isinstance(s, dict) else dict(zip(("do", "target", "text"), s)) for s in steps])
        for step, why in re.findall(r"^\d+\. SENT, NOT CONFIRMED: (.*?\"|front)\. (.*?) Check before", r[1], re.M): sent[step, why] += 1
        return r
    def close(self): self.p.stdin.close(); self.p.wait(5)
