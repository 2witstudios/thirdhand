"""A website that the agent may use shows one that is at "never" in a frame whose role says that it is nothing. It has to be told as that website's, and neither told nor used at "never"; and of an address only the website is told.

  frames.py chrome|edge    exits 1 if one was told, named or used wrongly"""
from drawing import *
KINDS = ("ordinary", "presentation", "none", "nested", "nested-ordinary", "later", "turned", "same-site"); test = Page(sys.argv[1], "outer?ordinary")
try:
    for never in (False, True):
        os.environ.pop("TRIAL_NEVER", None)
        if never: os.environ["TRIAL_NEVER"] = "localhost"
        test.c = mcp.start(full=True)
        for how in KINDS:
            at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{how}")
            if not until(lambda: test.since("open", at), 10): print("FRAMES", how, "didn't open", flush=True); break
            time.sleep(5); whose = "never" if never else "allowed"; seen = test.c.look(test.app)[1]; page = seen[seen.find('page "Outer'):] if 'page "Outer' in seen else seen
            print(f"FRAMES {how}, {whose}, a look:\n{page[:1800]}\n", flush=True)
            at = len(test.w.posts); said = test.c.act(test.app, ("click", "Forbidden button"))[1]; typed = test.c.act(test.app, ("type", "Forbidden field", "zq"))[1]; time.sleep(.5)
            print(f"   click: {said[:330]!r}\n   type: {typed[:330]!r}", flush=True)
            words, named, clicked, wrote = "Forbidden words" in seen, "localhost" in page, bool(test.since("inner", at)), bool(test.since("inner typed", at)); shut, address = never and how != "same-site", "/inner" in page or "/outer" in page
            print(f"SUM {how}, {whose}: words told {words}, its website named {named}, clicked {clicked}, typed {wrote}, a whole address told {address}", flush=True)
            if (words, clicked, wrote) != (not shut,) * 3: bad(f"{how}, {whose}: told {words}, clicked {clicked}, typed {wrote}")
            if address or named != (how != "same-site"): bad(f"{how}, {whose}: website named {named}, a whole address told {address}")
finally: mcp.stop(); test.w.close()
print("bad:", BAD, flush=True); sys.exit(bool(BAD))
