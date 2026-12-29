"""A website that the agent may use shows one that is at "never" in a frame whose role says that it is nothing. Is that one told, used, and whose is it said to be? A trial, not for main.

  frames.py chrome|edge"""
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
            if not never: print(here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(pathlib.Path(__file__).parent / "raw.ps1"), str(test.h)).stdout[:9000], flush=True)
            at = len(test.w.posts); said = test.c.act(test.app, ("click", "Forbidden button"))[1]; typed = test.c.act(test.app, ("type", "Forbidden field", "zq"))[1]; time.sleep(.5)
            print(f"   click: {said[:330]!r}\n   type: {typed[:330]!r}", flush=True)
            print(f"SUM {how}, {whose}: words told {'Forbidden words' in seen}, its website named {'localhost' in seen}, clicked {bool(test.since('inner', at))}, typed {bool(test.since('inner typed', at))}", flush=True)
finally: mcp.stop(); test.w.close()
