"""How often Windows refuses a window that asks for the front once, right after a key: without thirdhand, with it idle, and just after steps of it."""
import ctypes, json, os, subprocess, sys, time
sys.path.insert(0, "app/windows/suite")
import here, mcp
u = ctypes.windll.user32; u.GetForegroundWindow.restype = ctypes.c_void_p
def tries(name, n, before=lambda: None):
    came, fronts = 0, []
    for i in range(n):
        before(); was = here.front_app().split("\\")[-1]
        u.keybd_event(16, 0, 0, 0); u.keybd_event(16, 0, 2, 0)
        t = time.time(); p = subprocess.Popen([here.WITNESS, "0.6", "0.1", "0.1"], stdout=subprocess.PIPE, text=True); first = p.stdout.readline().strip(); took = time.time() - t
        time.sleep(.15); now = here.front_app().split("\\")[-1]; said = p.stdout.readline().strip(); p.wait()
        ok = "witness" in now; came += ok
        if not ok: fronts.append((i, was, now, round(took * 1000), said[:80]))
        time.sleep(.4)
    print(f"ASKS {name}: it came {came} of {n}; not: {fronts}", flush=True)
mcp.stop()
tries("without thirdhand", 45)
agent = mcp.start(full=True)
tries("thirdhand idle", 25)
here.app_up("HandFixture"); time.sleep(3)
def step(): agent.tool("look", app="HandFixture")
def act(): print(agent.tool("act", app="HandFixture", steps=[{"do": "click", "target": "Refresh"}])[1][:90]) if False else agent.tool("act", app="HandFixture", steps=[{"do": "click", "target": "News"}])
tries("after a step", 25, act)
here.close("HandFixture"); mcp.stop()
tries("without thirdhand again", 25)
