"""Where a link leads is told by its address, never by its words. One to the website it stands on runs without a question, one to another website is
asked about by that website's name, and one without an address that leads anywhere is asked about like a button. Nobody says yes here."""
import pathlib, re, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import start; from web import Web; from here import keep
bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or (bad.append(name), keep(name))
def until(there, seconds=8):
    end = time.time() + seconds
    while not there() and time.time() < end: time.sleep(.05)
    return there()
for browser, exe in (("Chrome", "Google/Chrome/Application/chrome.exe"), ("Edge", "Microsoft/Edge/Application/msedge.exe")):
    c = start(asks=True); w = Web("links", browser=exe); a, port = str(w.pid), w.server.server_port; other, own = f"localhost:{port}", f"127.0.0.1:{port}"
    def click(name):
        """What it said of the click, and whether the page heard it."""
        ref = re.search(rf'\[(e\d+)\] link "{re.escape(name)}"', c.look(a)[1]); before = len(w.state["went"])
        if not ref: return "it isn't in the look", False
        _, out, _ = c.act(a, ("click", ref[1])); time.sleep(.4); return " ".join(out.split("Window now")[0].split()), len(w.state["went"]) > before
    try:
        shown = lambda: c.look(a)[1]; until(lambda: '"Far other"' in shown()); print("\n".join(l for l in shown().splitlines() if "link " in l or "page " in l), flush=True)
        for name in ("Kestrel", "Osprey", "Near own", "Far own", "Whimbrel"):
            said, heard = click(name); check(f"{browser}: {name} leads to its own website, and nobody is asked", heard and "asked" not in said, said)
        for name, to in (("Plover", other), (f"http://{own}/there", other), ("Near other", other), ("Far other", own)):
            said, heard = click(name); check(f"{browser}: {name} leads to another website, and that is asked about by its name", not heard and "REFUSED" in said and to in said.split("REFUSED", 1)[1].replace(name, ""), said)
        for name in ("Merlin", "Dunlin", "Curlew", "Avocet"):
            said, heard = click(name); print(f"said {name}: {said[:500]}", flush=True); check(f"{browser}: {name} leads to no website, and is asked about", not heard and "REFUSED" in said, said)
        ref = re.search(r'\[(e\d+)\] link "Whimbrel"', shown())[1]; went = len(w.state["went"]); w.goes.put(f"http://{other}/there"); until(lambda: w.state.get("shifted"))
        said = " ".join(c.act(a, ("click", ref))[1].split("Window now")[0].split()); time.sleep(.4)
        check(f"{browser}: one whose address is another by now isn't pressed as what it was", len(w.state["went"]) == went and "confirmed: click" not in said, (said, w.state["went"]))
    finally: w.close()
mcp.stop(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
