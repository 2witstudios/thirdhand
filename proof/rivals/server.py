"""An MCP server of any maker, spoken to over its standard input and output. It counts what an agent would pay for."""
import json, os, subprocess, threading

OURS = ("GITHUB_", "RUNNER_", "ACTIONS_", "PROOF", "THIRDHAND", "CI")
ENV = {**{k: v for k, v in os.environ.items() if not k.upper().startswith(OURS)}, "DO_NOT_TRACK": "1"}


class Server:
    def __init__(self, command, seconds=60, errors=None, **also):
        self.p = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(errors, "ab") if errors else subprocess.DEVNULL, env={**ENV, **also})
        self.seconds, self.id, self.calls, self.characters, self.pictures, self.structured, self.asked = seconds, 0, 0, 0, 0, {}, []
        self.answers, self.new = {}, threading.Condition(); threading.Thread(target=self._read, daemon=True).start()
        self.about = self._ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "client", "version": "1"}})["result"]
        self._send({"method": "notifications/initialized"})
    def _read(self):
        for line in self.p.stdout:
            m = json.loads(line)
            if "method" in m:
                if m["method"].startswith(("elicitation/", "sampling/")): self.asked.append(f"{m['method']}: {json.dumps(m.get('params'))[:300]}")
                if "id" in m: self._send({"id": m["id"], "result": {}} if m["method"] == "ping" else {"id": m["id"], "error": {"code": -32601, "message": "not supported"}})
                continue
            with self.new: self.answers[m["id"]] = m; self.new.notify_all()
        with self.new: self.answers[None] = "ended"; self.new.notify_all()
    def _send(self, m): self.p.stdin.write(json.dumps({"jsonrpc": "2.0", **m}).encode() + b"\n"); self.p.stdin.flush()
    def _ask(self, method, params):
        self.id += 1; i = self.id; self._send({"id": i, "method": method, "params": params})
        with self.new: self.new.wait_for(lambda: i in self.answers or None in self.answers, self.seconds)
        return self.answers.pop(i, {"error": {"message": "the server ended" if None in self.answers else f"no answer in {self.seconds} s"}})
    def tools(self): return self._ask("tools/list", {})["result"]["tools"]
    def call(self, name, **arguments):
        """(worked, text). A picture is counted apart from the characters."""
        self.calls += 1; m = self._ask("tools/call", {"name": name, "arguments": arguments})
        if "error" in m: text, bad = m["error"]["message"], True
        else:
            content = m["result"].get("content", []); bad = m["result"].get("isError", False)
            text = "\n".join(c["text"] for c in content if c["type"] == "text"); self.pictures += sum(c["type"] == "image" for c in content); self.structured = m["result"].get("structuredContent") or {}
        self.characters += len(text); return not bad, text
    def close(self):
        self.p.stdin.close()
        try: self.p.wait(5)
        except subprocess.TimeoutExpired: self.p.kill()
