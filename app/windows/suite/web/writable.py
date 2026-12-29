"""What a look tells of a page that can be written in as a whole: which kind of control it is, and whether its website stands with it. A trial, not for main.

  writable.py chrome|edge"""
from drawing import *
test = Page(sys.argv[1], "writable?plain"); test.c = mcp.start(full=True)
try:
    for how in ("plain", "design", "body", "html", "empty-design", "frame-design"):
        at = len(test.w.posts); how == "plain" or test.w.goes.put(f"go {test.w.url}writable?{how}")
        if how != "plain" and not until(lambda: test.since("open", at), 10): print("WRITABLE", how, "didn't open", flush=True); break
        time.sleep(4); print(f"WRITABLE {how}, first look:\n{test.c.look(test.app)[1][:2500]}\n", flush=True); print(f"WRITABLE {how}, second look:\n{test.c.look(test.app)[1][:2500]}\n", flush=True)
finally: mcp.stop(); test.w.close()
