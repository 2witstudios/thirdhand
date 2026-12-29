import pathlib, statistics, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import web, mcp; from mcp import start
rows = "".join(f'<div role=option aria-selected={"true" if not n else "false"}>Order {n}</div>' for n in range(500))
(web.HERE / "left.html").write_text(f'<!doctype html><title>Long</title><div role=listbox aria-label=Orders>{rows}</div><script>for (const e of document.querySelectorAll("[role=option]")) e.onclick = () => {{ for (const x of document.querySelectorAll("[aria-selected=true]")) x.setAttribute("aria-selected", "false"); e.setAttribute("aria-selected", "true"); navigator.sendBeacon("/did", JSON.stringify([e.textContent])); }}; onload = () => fetch("/state", {{ method: "POST", body: "[1]" }})</script>', encoding="utf8")
exe = {"Chrome": "Google/Chrome/Application/chrome.exe", "Edge": "Microsoft/Edge/Application/msedge.exe"}[sys.argv[1]]
c = start(full=True); w = web.Web("left", browser=exe); took = []
try:
    end = time.time() + 20
    while "Order 1" not in c.look(str(w.pid))[1] and time.time() < end: time.sleep(.2)
    for _ in range(30): t = time.perf_counter(); out = c.look(str(w.pid))[1]; took.append((time.perf_counter() - t) * 1000)
    t = time.perf_counter(); ok, said, _ = c.act(str(w.pid), ("click", "Order 450")); ms = round((time.perf_counter() - t) * 1000)
    print("a click far down:", ok, ms, "ms |", [l for l in said.splitlines() if l[:2] == "1."], "| selected:", [l.strip() for l in c.look(str(w.pid))[1].splitlines() if l.endswith(" selected")], "| the page:", w.did)
    print("rows told:", out.count("Order "), "| median", round(statistics.median(took)), "ms | least", round(min(took)), "| most", round(max(took)))
finally: w.close(); mcp.stop()
