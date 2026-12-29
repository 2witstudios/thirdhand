"""The first look at a page with 500 options that nobody has read yet, ten times, each at the page loaded anew.  long.py Chrome|Edge NAME"""
import pathlib, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import web, mcp; from mcp import start
(web.HERE / "left.html").write_text('''<!doctype html><title>Long</title><div role=listbox aria-label=Orders id=all></div><script>
const n = +(sessionStorage.n || 0) + 1; sessionStorage.n = n; const all = document.getElementById("all");
for (let i = 0; i < 500; i++) { const e = document.createElement("div"); e.setAttribute("role", "option"); e.setAttribute("aria-selected", String(!i)); e.textContent = `Order ${i} r${n}`; all.append(e);
  e.onclick = () => { for (const x of all.children) x.setAttribute("aria-selected", String(x === e)); navigator.sendBeacon("/did", JSON.stringify([e.textContent])); }; }
fetch("/again").then(() => location.reload()); onload = () => fetch("/state", { method: "POST", body: JSON.stringify([n]) });</script>''', encoding="utf8")
exe = {"Chrome": "Google/Chrome/Application/chrome.exe", "Edge": "Microsoft/Edge/Application/msedge.exe"}[sys.argv[1]]
c = start(full=True); w = web.Web("left", browser=exe); a = str(w.pid); name = sys.argv[2]
def until(there, seconds):
    end = time.time() + seconds
    while not there() and time.time() < end: time.sleep(.01)
    return there()
try:
    assert until(lambda: "Order 1 r" in c.look(a)[1], 20), "the page wasn't read"
    for _ in range(10):
        before = w.state[0]; w.again.set()
        if not until(lambda: w.state[0] > before, 8): raise SystemExit("the page didn't come back")
        time.sleep(1); t = time.perf_counter(); out = c.look(a)[1]; ms = (time.perf_counter() - t) * 1000
        # Only a look that has the new page's names was a real one.
        rows = out.count(f" r{w.state[0]}\""); print(f"LOOK | {name} | {ms:.1f} | {rows} rows", flush=True)
        with open("looks.txt", "a", encoding="utf8") as f: f.write(f"{name} {ms:.1f} {rows}\n")
    t = time.perf_counter(); ok, said, _ = c.act(a, ("click", f"Order 250 r{w.state[0]}")); print(f"CLICK | {name} | {ok} | {(time.perf_counter() - t) * 1000:.0f} ms | {w.did} | {said.splitlines()[:1]}", flush=True)
finally: w.close(); mcp.stop()
