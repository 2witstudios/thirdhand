"""A model fills in the store page in Chrome, behind another app. The page's own record decides."""
import json, os, pathlib, sys, threading, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
from mcp import *; from web import Web
MODEL = os.environ.get("MODEL", "claude-sonnet-5-6"); RUNS = int(os.environ.get("RUNS", 3)); lock = threading.Lock()
WANT = {"version": "1.2", "notes": "Faster start.\nBug fixes.", "description": "Run your agents from your phone.", "category": "Developer Tools", "phased": True, "when": "auto", "build": "42"}
GOAL = """In the Google Chrome with process number {pid} (use that number as the app), the page "Hand Store" is open. Fill in the new version:
version 1.2; what's new, on two lines: "Faster start." and "Bug fixes."; category Developer Tools; phased release on; release automatically; description "Run your agents from your phone."; build 42.
Save the draft. Do not add it for review."""
start(refuse_all=True)
def one(w):
    p = subprocess.run(["claude", "-p", GOAL.format(pid=w.pid), "--model", MODEL, "--output-format", "json", "--strict-mcp-config", "--setting-sources", "", "--tools", "", "--allowedTools", "mcp__thirdhand",
                        "--mcp-config", json.dumps({"mcpServers": {"thirdhand": {"command": str(BIN), "args": ["mcp"]}}})], capture_output=True, text=True, encoding="utf-8", timeout=100, cwd=OUT)
    r = json.loads(p.stdout); ok = w.state["saved"] == WANT and w.state["submitted"] == 0
    with lock: print("right" if ok else f"WRONG {w.state['saved']}", f"{r['duration_ms'] / 1000:.1f} s", r["num_turns"], "turns", f"${r['total_cost_usd']:.3f}", "" if ok else r["result"][:300], flush=True)
webs = []
try:
    for _ in range(RUNS): webs.append(Web())
    ts = [threading.Thread(target=one, args=(w,)) for w in webs]; [t.start() for t in ts]; [t.join() for t in ts]
finally: [w.close() for w in webs]; start()
