"""A part of a page that is another website's, or can't be told, with a caller to whom nothing is allowed yet. The person is asked about the page and then
about the part, by a question of its own, and what they say holds: a yes lets an agent read it, click and type there, a no or a "never" doesn't.
  frames_ask.py chrome|edge

ordinary: a frame of another website. twin: the same, and the page around has a button of the same name. blank: a frame that the page wrote into.
document: a part of the page that calls itself one. An agent goes the way it is told: a look, a look with the name after "Not shown", and then a step."""
from drawing import *
if "CI" not in os.environ: sys.exit("this takes the front. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); ASKED = here.OUT / "frames-asked.txt"; port = test.w.url.rstrip("/").rsplit(":", 1)[1]; UNTOLD = "a website that can't be told"
# What is allowed beforehand, what the person says, what is at "never", and to a part.
WAYS = {"all allowed": (None, None, None), "once": ("once", None, None), "until it closes, the part once": ("closes", None, None), "until it closes, the part no": ("closes", None, "no"),
        "once, never this one": ("once", "localhost", None), "once, never another": ("once", "example.org", None)}
def said(at): return [s["what"] for _, s in list(test.w.posts)[at:]]
def asked():
    all_ = ASKED.read_text(encoding="utf-8", errors="replace").splitlines() if ASKED.exists() else []; ASKED.unlink(missing_ok=True); return [q.split(" / ")[1] for q in all_ if " / " in q]
def tail(out): return " ".join(out.split("</window>")[-1].split())[:420]
def ref(out): found = re.search(r'\[(e\d+)\] button "Forbidden button"', out.split(" on localhost", 1)[-1] if " on localhost" in out else out); return found and found[1]
COUNT = collections.Counter()
try:
    for way, (ask, never, part) in WAYS.items():
        for var, value in (("TRIAL_ASK", ask), ("TRIAL_NEVER", never), ("TRIAL_PART", part)):
            if value: os.environ[var] = value
            else: os.environ.pop(var, None)
        mcp.more = ["--answers", str(ASKED)] if ask else []; test.c = mcp.start(asks=bool(ask), full=not ask)
        for page in ("ordinary", "twin", "blank", "document"):
            untold = page in ("blank", "document"); name = UNTOLD if untold else f"localhost:{port}"
            # A website that is at "never" could be any that can't be told, so those are, too.
            may = not part and not (never and (untold or never == "localhost"))
            at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{page}")
            if not until(lambda: "open" in said(at), 12): bad(f"{way}, {page}: it didn't open"); continue
            until(lambda: "Outer button" in test.c.look(test.app)[1], 15); time.sleep(3.2); asked()
            def check(what, ok, out, does=None):
                # Every question names the page or the part, and the part's is one of its own.
                asks = asked(); of_part = [q for q in asks if q.startswith("Open and use ") and (" in 127.0.0.1" in q or "every part of 127.0.0.1" in q)]
                must = ask and (what == "a look with its name" and (may or part) or what.startswith("its ") and may)
                # A yes until it closes to the page is given once.
                right = bool(of_part) == bool(must) and not (ask == "closes" and what != "a plain look" and f"Open and use 127.0.0.1:{port}" in asks); COUNT[way, what, "ok" if ok else "FAIL", "asked about the part" if of_part else "not asked about it"] += 1
                print(f"PART {way} | {page} | {what}: {'as it should' if ok else 'WRONG'}, the questions {'as they should' if right else 'WRONG'} | asked {asks} | {(' '.join(out.split('Window now:')[0].split())[:420] if does else tail(out))!r}", flush=True)
                if not ok: bad(f"{way}, {page}: {what}")
                if not right: bad(f"{way}, {page}: {what}, asked about the part {of_part}")
            def step(what, does, *do):
                at = len(test.w.posts); out = test.c.act(test.app, do)[1]; until(lambda: does in said(at), 1.5); did = said(at)
                check(what, (does in did) == (may or does == "outer") and (not may or "twin" not in did), out, does)
            out = test.c.look(test.app)[1]; words = "Forbidden words" in out
            check("a plain look", "Outer button" in out and words == (not ask) and (not ask or name in tail(out)), out)
            out = test.c.look(test.app, filter=name)[1] if ask else out; check("a look with its name", ("Forbidden words" in out) == may, out)
            step("its button, by its ref", "inner", "click", ref(out) if may and ref(out) else "Forbidden button")
            step("its field, by its name", "inner typed", "type", "Forbidden field", "zq")
            # Without a yes the agent knows of the page's own button only, and that is the one it presses.
            if page != "twin": step("its button, by its name", "inner", "click", "Forbidden button")
            else:
                at = len(test.w.posts); out = test.c.act(test.app, ("click", "Forbidden button"))[1]; time.sleep(1)
                if may and "twin" in said(at): bad(f"{way}, {page}: the button of the page around was pressed instead")
                print(f"PART {way} | {page} | the name that two have: did {said(at)}, asked {asked()} | {' '.join(out.split('Window now:')[0].split())[:420]!r}", flush=True)
            step("a button of the page around", "outer", "click", "Outer button")
            # A key that names no control goes to what has the cursor. In a part of another website that website's answer counts, however the cursor got there.
            for how, *puts in (("its own click there", "click", "Forbidden field"), ("the page's own doing", "click", "Take the field")) if page == "ordinary" else ():
                if puts[1] == "Forbidden field" and not may: continue
                for key in ("z", "return"):
                    at = len(test.w.posts); put = test.c.act(test.app, puts)[1]; until(lambda: "inner cursor" in said(at), 1.5); had = "inner cursor" in said(at) or key == "return"; asked()
                    at = len(test.w.posts); out = test.c.act(test.app, ("press", key))[1]; until(lambda: any(s.startswith("inner key") for s in said(at)), 1.5); came = any(s.startswith("inner key") for s in said(at)); asks = asked()
                    named = any("localhost" in q for q in asks); ok = came == may and (named or not (ask and may)); what = f"a key without a control, after {how}"; COUNT[way, what, "ok" if ok and had else "FAIL", "asked about the part" if named else "not asked about it"] += 1
                    print(f"KEY {way} | {what} | {key}: {'arrived' if came else 'did not arrive'}, {'as it should' if ok else 'WRONG'} | the frame's field got the cursor {had} | asked {asks} | {' '.join(out.split('Window now:')[0].split())[:420]!r}{'' if had else ' | putting it there: ' + ' '.join(put.split())[:300]}", flush=True)
                    if not ok or not had: bad(f"{way}: {key}, {what}{'' if had else ', the cursor was not there'}")
finally: mcp.stop(); mcp.more = []; [os.environ.pop(v, None) for v in ("TRIAL_ASK", "TRIAL_NEVER", "TRIAL_PART")]; test.w.close()
print("TOTAL"); [print("  ", n, k) for k, n in sorted(COUNT.items())]; print("BAD:", BAD, flush=True); sys.exit(bool(BAD))
