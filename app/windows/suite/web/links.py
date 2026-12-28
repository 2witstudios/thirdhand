"""Where a link leads is told by its address, never by its words. One to the website it stands on runs without a question, one to another website is
asked about by that website's name, and one without an address that leads anywhere is asked about like a button. The agent may use the page's own
website and no other, and nobody says yes here."""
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
    c = start(chat=True); w = Web("links", browser=exe); a, port = str(w.pid), w.server.server_port; other, own = f"localhost:{port}", f"127.0.0.1:{port}"
    def may(*sites):
        c.caller = {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}],
                    "kept": [{"id": "apps", "app": "*", "answer": "allow"}, *({"id": site, "site": site, "answer": "allow"} for site in sites)]}
    def click(name):
        """What it said of the click, and whether the page heard it."""
        ref = re.search(rf'\[(e\d+)\] link "{re.escape(name)}"', c.look(a)[1]); before = len(w.state["went"])
        if not ref: return "it isn't in the look", False
        c.asked.clear(); _, out, _ = c.act(a, ("click", ref[1])); time.sleep(.4)
        return " ".join(out.split("Window now")[0].split()) + f" ASKED {c.asked}", len(w.state["went"]) > before
    def asks_for(site, said):
        """A question for one website is sent as the rule it would become, and not in words. One that offers no rule can be asked at the computer."""
        return "REFUSED" in said and "asked:" in said and (site is None or any((rule or {}).get("site") == site for _, rule, _ in c.asked))
    try:
        may(own); shown = lambda: c.look(a)[1]; until(lambda: '"Near other"' in shown()); print("\n".join(l for l in shown().splitlines() if "link " in l or "page " in l), flush=True)
        for name in ("Kestrel", "Osprey", "Near own", "Whimbrel", "Dotterel"):
            said, heard = click(name); check(f"{browser}: {name} leads to its own website, and nobody is asked", heard and not c.asked, said)
        for name, to in (("Plover", other), (f"http://{own}/there", other), ("Near other", other)):
            said, heard = click(name); check(f"{browser}: {name} leads to another website, and that is asked about by its name", not heard and asks_for(to, said), said)
        for name in ("Merlin", "Dunlin", "Curlew", "Avocet"):
            said, heard = click(name); check(f"{browser}: {name} leads to no website, and is asked about", not heard and asks_for(None, said) and not asks_for(other, said), said)
        # A page gives a link another address and changes nothing else. Chromium doesn't pass that on, so the old one is all that anybody can know: FINDINGS, "Where a link leads".
        leads = lambda name: until(lambda: f'link "{name}" = "http://{other}/there"' in shown(), 3)
        w.goes.put(f"http://{other}/there"); until(lambda: w.state.get("alone")); print(f"known {browser}: with only its address changed, a link's new one is {'told now: the finding is out of date' if leads('Dotterel') else 'not told in 3 s'}", flush=True)
        # With something else about it, here its language, the browser tells both.
        w.goes.put(f"http://{other}/there"); until(lambda: w.state.get("shifted")); check(f"{browser}: a new address is told along with another change", leads("Whimbrel"), shown())
        said, heard = click("Whimbrel"); check(f"{browser}: one whose address is another by now isn't pressed as what it was", not heard and asks_for(other, said), said)
        # In a frame of the other website, for one who may use both.
        may(own, other); w.goes.put("far"); until(lambda: '"Far other"' in shown())
        for name in ("Far own", "Far other", "Plover"): said, heard = click(name); check(f"{browser}: {name} leads to a website that this agent may use, and nobody is asked", heard and not c.asked, said)
    finally: w.close()
mcp.stop(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
