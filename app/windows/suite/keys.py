"""The person writes in one window of a browser, and the agent works in another of the same one. A key of the agent's never goes into
their text, by itself as little as after other steps, and does go to the agent's page. Takes the front and the keyboard."""
import ctypes, os, pathlib, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks, mcp
from ctypes import wintypes as t
from mcp import start
from web import Web
if not ("CI" in os.environ or "--nobody-here" in sys.argv): sys.exit("this takes the front and the keyboard. Run it in CI, or with --nobody-here")
NO = "no key was sent: the app's cursor isn't known to be in the window you work in"; bad = []
def says(name, good, saw): print("ok  " if good else "FAIL", name, *([] if good else [saw]), flush=True); good or bad.append(name)
def title(window): name = ctypes.create_unicode_buffer(200); clicks.u.GetWindowTextW(t.HWND(window), name, 200); return name.value
c = start(full=True); w = Web(); a = str(w.pid); them = clicks.Beside(w, w.url + "mine")
def key(name, sent, version, *first):
    """Their text is whole, and the key went into the agent's field or the answer says why not."""
    before = title(them.window); ok, out, ms = c.act(a, *first, ("press", "backspace")); time.sleep(.7); after = title(them.window)
    says(f"{name} ({ms} ms)", after == before and before.startswith("Mine") and (NO not in out) == sent and w.state["version"] == version, (before, after, w.state["version"], out[:600]))
def writes(): clicks.click(600, 520); time.sleep(.6); front = clicks.u.GetForegroundWindow(); front == them.window or says("their window is in front", False, front)
try:
    c.look(a); them.on = False
    with them:
        writes(); key("they write, and the agent has used nothing yet: no key", False, "")
        ok, out, _ = c.act(a, ("type", "Version", "mine")); says("the agent has written in its page", w.state["version"] == "mine", out[:600])
        writes(); key("they write, and the agent has its page: no key", False, "mine")
        over = clicks.Person(); time.sleep(.5); front = over.front(); time.sleep(1.5); c.act(a, ("type", "Version", "mine"))
        key("they are in another app: the agent's page has it", True, "min"); says("that app stays in front", front and clicks.u.GetForegroundWindow() == over.window, front); over.p.kill(); time.sleep(.5)
finally: w.close()
mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
