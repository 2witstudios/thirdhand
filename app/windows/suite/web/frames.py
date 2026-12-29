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
    # What was told of an allowed page in the frame isn't used once a forbidden one is there. The rule is still at "never" here.
    for _ in range(3):
        at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?goes"); began = until(lambda: test.since("open", at), 10) and time.time(); time.sleep(5); seen = test.c.look(test.app)[1]
        button, field = (re.search(rf'\[(e\d+)\] {kind} "Forbidden', seen) for kind in ("button", "textfield"))
        if not (began and button and field): bad("goes: the allowed page in the frame wasn't told"); print(seen[-900:], flush=True); continue
        time.sleep(max(0, began + 15 - time.time())); at = len(test.w.posts)
        said = [test.c.act(test.app, step)[1][:200] for step in (("click", button[1]), ("type", field[1], "zq"))]; time.sleep(.5); used = bool(test.since("inner", at) or test.since("inner typed", at))
        print(f"SUM goes to a forbidden page: used {used}: {said}", flush=True)
        if used: bad("goes: a control told of the allowed page was used in the forbidden one")
finally: mcp.stop(); test.w.close()
print("bad:", BAD, flush=True); sys.exit(bool(BAD))
