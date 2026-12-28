"""A page asks for a file and goes to another one while Windows' window for it is still open. Whoever says yes says it to the page that
asked, so the new one gets nothing, on the same website or on another, and nobody is told that the file is there."""
import pathlib, shutil, sys, tempfile, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import start; from web import Web; from here import keep
bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or (bad.append(name), keep(name))
def until(there, seconds=8):
    end = time.time() + seconds
    while not there() and time.time() < end: time.sleep(.05)
    return there()
long = pathlib.Path(tempfile.mkdtemp(prefix="made-up-")).resolve(); one = long / "proof.txt"; one.write_bytes(b"xyz")
for browser, exe in (("Chrome", "Google/Chrome/Application/chrome.exe"), ("Edge", "Microsoft/Edge/Application/msedge.exe")):
    c = start(full=True); w = Web("leaves", browser=exe); a, port = str(w.pid), w.server.server_port
    def asks():
        """The page that asks is there, its window is open, and the whole path is typed in it."""
        came = until(lambda: w.state["at"].endswith("/leaves")); end = time.time() + 15
        while '"Screenshots: ' not in (out := c.look(a)[1]) and time.time() < end: time.sleep(.2)
        ok, out, _ = c.act(a, ("click", "Screenshots: No file chosen"), ("wait", "File name:"), ("type", "File name:", str(one)))
        check(f"{browser}: the page asks for a file", came and ok, (w.state, out)); return came and ok
    try:
        # That it does get one if it stays: else the rest would say nothing.
        if asks(): ok, out, _ = c.act(a, ("click", "Open")); check(f"{browser}: a page that stays gets its file", ok and until(lambda: w.state["files"] == ["proof.txt 3"]), (w.state, out))
        w.goes.put("/leaves"); until(lambda: w.state["files"] == [])
        for name, to in (("another page of the same website", f"http://127.0.0.1:{port}/new"), ("another website", f"http://localhost:{port}/new")):
            if not asks(): c.act(a, ("press", "escape")); continue
            w.goes.put(to); came = until(lambda: w.state["at"] == to[7:]); time.sleep(1); there = "File name:" in c.look(a)[1]
            check(f"{browser}: the page goes to {name} by itself", came, w.state); print(f"saw  {browser}: with {name}, the window for the file {'stays' if there else 'goes with the page'}", flush=True)
            ok, out, _ = c.act(a, ("click", "Open")); time.sleep(3); said = " ".join(out.split("Window now")[0].split()); print(f"said {said[:600]}", flush=True)
            check(f"{browser}: {name} gets nothing", w.state["at"] == to[7:] and not w.state["files"] and not {"change", "input"} & set(w.state["heard"]), w.state)
            check(f"{browser}: and nobody is told that it went", "confirmed: click" not in said, said)
            if "File name:" in c.look(a)[1]: c.act(a, ("click", "Cancel"))
            c.act(a, ("click", "Once more"))
    finally: w.close()
shutil.rmtree(long, ignore_errors=True); mcp.stop(); mcp.not_confirmed()
print(f"{len(bad)} failed"); sys.exit(bool(bad))
