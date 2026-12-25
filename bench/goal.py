"""The same goals, done by the same agent with thirdhand over MCP and, if DESK points to it, an earlier command-line prototype.
Outcomes are checked outside the tool where possible. The jobs use different apps, so they run side by side."""
import json, os, pathlib, re, subprocess, threading, time
import here
from here import BIN, EDITOR, OUT
from mcp import Client, start
MODEL = os.environ.get("MODEL", "claude-sonnet-5-6"); RUNS = int(os.environ.get("RUNS", 3)); LOG = OUT / os.environ.get("LOG", "goal.jsonl")
STATE = OUT / "state.json"; NOTE = OUT / "goal-note.txt"; start(refuse_all=True); look = Client()  # nobody may be there to answer
def quit(n): here.close(n); time.sleep(.4)
def open_system(n, *file):
    """Calculator or the text editor: never one the person already has open."""
    quit(n); before = here.pids(n)
    if before and here.WINDOWS: raise SystemExit(f"{n} is already open; close it first")
    here.system_up(n, *file); time.sleep(1.5); here.opened(n, before)
def form_up(): quit("HandFixture"); STATE.unlink(missing_ok=True); here.app_up("HandFixture", "form", STATE); time.sleep(1.5)
def form_ok(): return json.loads(STATE.read_text()) == {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}
def calc_up(): open_system("Calculator")
def calc_ok(): return "69104" in re.sub(r"[^0-9]", "", "".join(l for l in look.look("Calculator")[1].splitlines() if "button" not in l))
def note_up(): quit(EDITOR); NOTE.write_text("milk\neggs"); open_system(EDITOR, NOTE)
def note_ok(): return NOTE.read_text().strip() == "milk\neggs\nbread"
def hard_up(app):
    def up():
        quit(app); f = OUT / f"{app}.json"; f.unlink(missing_ok=True); here.app_up(app, f); time.sleep(1.2)
    return up
def hard_ok(app, want): return lambda: json.loads((OUT / f"{app}.json").read_text()) == want
PEOPLE = [("Mia Holt", "mia@example.com", "Sales"), ("Sam Reed", "sam@example.com", "Support"), ("Ivo Lind", "ivo@example.com", "Engineering"), ("Noor Aziz", "noor@example.com", "Sales"), ("Tess Vale", "tess@example.com", "Support"), ("Raj Iyer", "raj@example.com", "Engineering")]
TASKS = {
 "form": (form_up, form_ok, "In the app HandFixture (already open), create a customer: Ada Lovelace, ada@example.com, plan Team, newsletter on. Finish when the app says the customer was created."),
 "calc": (calc_up, calc_ok, "In the Calculator app (already open), work out 1234 × 56 using its buttons, leave the result on its display, and tell me what it shows."),
 "orders": (hard_up("HandOrders"), hard_ok("HandOrders", {"changed": [f"{1001 + i}:Shipped" for i in range(60) if i % 6 in (0, 2) and i % 4 and 20 + i * 37 % 180 > 120]}),
            "In the app HandOrders (already open) there is a table of 60 orders. Mark as shipped every order that is pending, is from Ana Silva, and is over $120. Change no other order."),
 "entry": (hard_up("HandEntry"), hard_ok("HandEntry", {"contacts": ["|".join(p if p[0] != "Sam Reed" else ("Sam Reed", "sam.reed@example.com", "Support")) for p in PEOPLE]}),
            "In the app HandEntry (already open), add these contacts in this order, following anything the app says about an address: " + "; ".join(", ".join(p) for p in PEOPLE) + "."),
 "settings": (hard_up("HandSettings"), hard_ok("HandSettings", {"volume": 80, "backups": 7, "theme": "Dark", "mailSound": False, "chatSound": True, "verify": True, "applied": True}),
            "In the app HandSettings (already open): use the dark theme, play a sound for chat but not for mail, set the alert volume to 80, keep 7 backups, and turn on verifying after backup. Then apply."),
 "note": (note_up, note_ok, f'In {EDITOR}, goal-note.txt is open. Add the line "bread" at the end of the document and save it with the app.'),
}
TOOLS = {
 "mcp": ["--tools", "", "--allowedTools", "mcp__thirdhand", "--mcp-config", json.dumps({"mcpServers": {"thirdhand": {"command": str(BIN), "args": ["mcp"]}}})],
}
if "DESK" in os.environ:
    DESK = pathlib.Path(os.environ["DESK"]).resolve(); (OUT / "bin").mkdir(exist_ok=True); w = OUT / "bin/desk"
    w.write_text(f'#!/bin/sh\nexec "{DESK}/build/desk.app/Contents/MacOS/desk" "$@"\n'); w.chmod(0o755)
    TOOLS["cli"] = ["--tools", "Bash", "--allowedTools", "Bash(desk:*)", "--append-system-prompt", "Use the `desk` command.\n" + (DESK / "skill/desk/SKILL.md").read_text()]
env = dict(os.environ, PATH=f"{OUT}/bin:{os.environ['PATH']}"); lock = threading.Lock()
def one(task, tool):
    up, ok, goal = TASKS[task]; up(); t = time.time(); calls, r, ready, asked = [], {}, 0, 0
    p = subprocess.Popen(["claude", "-p", goal + " You may bring the app to the front if you need to; don't ask me anything.", "--model", MODEL, "--output-format", "stream-json", "--verbose", "--strict-mcp-config", "--setting-sources", "", "--no-session-persistence", "--max-budget-usd", "1", *TOOLS[tool]], stdout=subprocess.PIPE, stdin=subprocess.DEVNULL, text=True, encoding="utf-8", env=env, cwd=OUT)
    kill = threading.Timer(120, p.kill); kill.start()
    for l in p.stdout:
        m = json.loads(l)
        if m.get("subtype") == "init": ready = time.time() - t
        if m["type"] == "assistant": calls += [json.dumps(c["input"], ensure_ascii=False)[:600] for c in m["message"]["content"] if c["type"] == "tool_use"]
        if m["type"] == "user": asked += l.count("the person didn't allow")
        if m["type"] == "result": r = m
    kill.cancel(); wall = time.time() - t
    try: good = ok()
    except Exception as e: good = False; r["result"] = repr(e)
    row = dict(task=task, tool=tool, model=MODEL, ok=good, s=round(wall, 1), ready=round(ready, 1), turns=r.get("num_turns"), asked=asked, usd=round(r.get("total_cost_usd") or 0, 4), denied=len(r.get("permission_denials") or []), load=here.load(), state=(OUT / f'Hand{task.title()}.json').read_text() if (OUT / f'Hand{task.title()}.json').exists() else '', calls=calls, said=str(r.get("result"))[-200:])
    with lock: LOG.open("a", encoding="utf-8").write(json.dumps(row, ensure_ascii=False) + "\n"); print({k: row[k] for k in ("task", "tool", "ok", "s", "ready", "turns", "asked", "usd", "denied", "load")}, flush=True)
def lane(task):
    for i in range(RUNS):
        for tool in (list(TOOLS) if i % 2 else list(TOOLS)[::-1]): one(task, tool)
ts = [threading.Thread(target=lane, args=(t,)) for t in os.environ.get("TASKS", ",".join(TASKS)).split(",")]
[t.start() for t in ts]; [t.join() for t in ts]
for a in ("HandFixture", "Calculator", EDITOR, "HandOrders", "HandEntry", "HandSettings"): here.close(a)
start()
