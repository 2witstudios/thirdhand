"""Temporary: what each tool offers and answers, to write its fastest route from. Nothing here is scored."""
import json, pathlib, re, shutil, sys, time
HERE = pathlib.Path(__file__).resolve().parent; sys.path[:0] = [str(HERE.parent / "apps")]
from check import App, here
from server import Server
OUT = pathlib.Path("build/explore"); OUT.mkdir(parents=True, exist_ok=True)
def which(n): return shutil.which(n) or sys.exit(f"no {n}")
TOOLS = {"cua": lambda: [which("cua-driver"), "mcp"], "cua-all": lambda: [which("cua-driver"), "mcp", "--legacy-mcp"], "agent-desktop": lambda: [which("agent-desktop"), "mcp"], "playwright": lambda: [which("playwright-mcp"), "--headless"]}
def say(who, s, name, **a):
    t = time.time(); ok, text = s.call(name, **a); print(f"\n### {who} {name} {json.dumps(a)[:400]} -> {'ok' if ok else 'ERROR'} {time.time() - t:.2f} s, {len(text)} characters\n{text[:3500]}", flush=True); return text
for who in sys.argv[1:]:
    s = Server(TOOLS[who]()); tools = s.tools(); (OUT / f"{who}.json").write_text(json.dumps([s.about, tools], indent=1), "utf-8")
    print(f"\n######## {who}: {s.about['serverInfo']}; {s.about.get('instructions', '')[:4000]}\n", ", ".join(t["name"] for t in tools), flush=True)
    for name in (("web",) if who == "playwright" else ("winforms", "web", "electron") if here.WINDOWS else ("appkit", "web", "electron")):
        app = App(name)
        try:
            pid = int(app.id); print(f"\n==== {name} {pid}", flush=True)
            if who == "cua":
                say(who, s, "apps"); say(who, s, "apps", select=pid); say(who, s, "computer")
            elif who == "cua-all":
                w = say(who, s, "list_windows", pid=pid); m = re.search(r'window_id\W+(\d+)', w)
                if m: say(who, s, "get_window_state", pid=pid, window_id=int(m[1]), include_screenshot=False); say(who, s, "get_window_state", pid=pid, window_id=int(m[1]), include_screenshot=False, query="Full name|Plan|Save")
            elif who == "agent-desktop":
                say(who, s, "desktop_list_windows"); say(who, s, "desktop_status")
                say(who, s, "desktop_snapshot", app={"winforms": "ProofWinForms", "web": "chrome", "electron": "electron", "appkit": "ProofAppKit"}[name], interactive_only=True)
            else:
                say(who, s, "browser_navigate", url=f"http://127.0.0.1:{app.server.server_port}/"); say(who, s, "browser_snapshot")
        finally: app.close()
    s.close()
