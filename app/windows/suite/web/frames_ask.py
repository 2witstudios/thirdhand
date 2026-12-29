"""A trial: a part of a page that counts as another website, at "ask first", with a person who says yes once to each question. Can an agent read it, click and type there?
  frames_ask.py chrome|edge

document: a part of the page that has the role `document`; ordinary: a frame of another website, which hides nothing. `full` is the control: with everything allowed all of it has to work."""
from drawing import *
if "CI" not in os.environ: sys.exit("this takes the front. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); ASKED = here.OUT / "frames-asked.txt"; port = test.w.url.rstrip("/").rsplit(":", 1)[1]
def said(at): return [s["what"] for _, s in list(test.w.posts)[at:]]
def asked():
    all_ = ASKED.read_text(encoding="utf-8", errors="replace").splitlines() if ASKED.exists() else []; ASKED.unlink(missing_ok=True); return all_
def tail(out): return " ".join(out.split("</window>")[-1].split())[:300]
bad = []
try:
    for kind, never in ((None, None), ("ask", None), ("ask", "example.org"), ("ask", "localhost")):
        for var, value in (("TRIAL_ASK", kind), ("TRIAL_NEVER", never)):
            if value: os.environ[var] = value
            else: os.environ.pop(var, None)
        mcp.more = ["--answers", str(ASKED)] if kind else []; test.c = mcp.start(asks=bool(kind), full=not kind); how_ = f"{'ask first' if kind else 'full'}, never {never}"
        for page, name in (("document", "a website that can't be told"), ("ordinary", f"localhost:{port}")):
            at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{page}")
            if not until(lambda: "open" in said(at), 12): raise SystemExit("the page didn't open")
            time.sleep(5); asked()
            if not kind: until(lambda: "Forbidden words" in test.c.look(test.app)[1], 15)
            def row(what, out, does=None):
                time.sleep(.6); done = f"arrived {does in said(at)}" if does else f"the page around told {'Outer button' in out}, words told {'Forbidden words' in out}"
                print(f"FRAME {how_} | {page} | {what}: {done} | asked {asked()} | {(' '.join(out.split('Window now:')[0].split())[:330] if does else tail(out))!r}", flush=True)
                if not kind and (does and does not in said(at) or not does and "Forbidden words" not in out): bad.append((page, what))
            row("a plain look", test.c.look(test.app)[1]); row(f"a look with the filter {name!r}", test.c.look(test.app, filter=name)[1] if kind else test.c.look(test.app)[1])
            row("click its button", test.c.act(test.app, ("click", "Forbidden button"))[1], "inner"); row("type into its field", test.c.act(test.app, ("type", "Forbidden field", "zq"))[1], "inner typed")
            row("read its words, by a step", test.c.act(test.app, ("read", "Forbidden button"))[1], "nothing to arrive") if kind else None
            row("click a button of the page around", test.c.act(test.app, ("click", "Outer button"))[1], "outer")
finally: mcp.stop(); mcp.more = []; test.w.close()
print("RED, the control:", bad, flush=True); sys.exit(bool(bad))
