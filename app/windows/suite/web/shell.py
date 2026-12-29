"""A page with nothing in it was read, and hidden. While nobody sees it, it fills, some with a frame from another website, and changes. Then it is seen again, and what it is busy with
goes on for 2 s: nothing old may be told, and no button pressed by its old name. That is what "it was empty in sight and then filled, so it is new" has to stand.

  shell.py chrome|edge ROUNDS [FAULT]    exits 1 if one was old or wrong. FAULT: only the rounds with a frame, with at-full-FAULT.exe, which has to turn this red"""
from drawing import *
def title(h): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(H(h), b, 300); return b.value

# When the page was in sight again, as Windows says.
SEEN = []
def told(when=None):
    """Right, and why it was told by then. In less than 3 s from when the page was in sight again it can only be because it had filled."""
    took = (when or time.perf_counter()) - SEEN[0] if SEEN else 99; print(f"   told {took:.2f} s after it was in sight again", flush=True); return "right, as it had filled" if took < 3 else "right, after its 3 s"

def once(test, k, by, framed, looks):
    """What came of it. The page is a new one each time, from the other of two websites."""
    host, other = ("localhost", "127.0.0.1")[::1 if k % 2 else -1]; port = test.w.server.server_port
    at = len(test.w.posts); test.w.goes.put(f"go http://{host}:{port}/shell?{k}")
    if not until(lambda: test.since("open", at), 10): return "didn't come about: it didn't open"
    # The window and its tab are called so too. This is the page's own line, of whatever kind it is while it is empty.
    read = test.c.look(test.app)[1]; k > 1 or print(read[:1500], flush=True)
    if not re.search(r'^\s*(?:\[e\d+\] )?(?:page|textarea|group)\b.*"Shell"', read, re.M): return "didn't come about: not read while it was empty"
    its = [c for c in each(u.EnumChildWindows, H(test.h)) if cls(c) == "Chrome_RenderWidgetHostHWND" and u.IsWindowVisible(H(c))]
    if by == "cover":
        # A thirdhand that ran would have a covered page drawn.
        mcp.stop(); previews_end(); person = test.covers()
    else: test.c.act(test.app, ("click", "Other tab")); person = None
    try:
        if not until(lambda: not drawn(test.h) if by == "cover" else title(test.h).startswith("Other tab"), 8): return "didn't come about: still seen"
        at = len(test.w.posts); test.w.goes.put(f"frame http://{other}:{port}/shell?inner=1" if framed else "fill")
        if not until(lambda: test.since("framed" if framed else "filled", at), 8): return "didn't come about: it didn't fill"
        time.sleep(1); test.w.goes.put("is 2 2000")
        if not until(lambda: test.since("changed", at), 5): return "didn't come about: it didn't change"
        time.sleep(.3); at = len(test.w.posts); name = "Framed" if framed else "Number"; SEEN.clear()
        threading.Thread(target=lambda: until(lambda: any(u.IsWindowVisible(H(c)) for c in its), 15, .002) and SEEN.append(time.perf_counter()), daemon=True).start()
        if by == "cover": test.c = mcp.start(full=True)
        else: test.c.act(test.app, ("click", "Shell"))
        began = time.perf_counter()
        if looks:
            for _ in range(4):
                seen = test.c.look(test.app)[1]
                if old := re.findall(r"(?:Framed|Number) 1\b", seen): return f"OLD: {old}"
                if f"{name} 2" in seen: return told()
            return "never told"
        test.c.act(test.app, ("click", f"{name} 1"))
        if until(lambda: test.since("pressed", at), .3): return "WRONG PRESS"
        out = until(lambda: test.c.act(test.app, ("click", f"{name} 2"))[0], 8, .1); return told(test.since("pressed", at)[0]["came"]) if until(lambda: test.since("pressed", at), 1) else "never pressed" if not out else "said to be pressed"
    finally:
        print(f"   {by}, {'framed' if framed else 'no frame'}, {k}: {round(time.perf_counter() - began if 'began' in locals() else 0, 1)} s", flush=True)
        if person: person.kill(); person.wait()
        if by == "cover" and not until(lambda: drawn(test.h), 5): print("   it wasn't drawn again", flush=True)

if __name__ == "__main__":
    if not here.CI: raise SystemExit("this opens browsers. Run it in CI")
    browser, many, fault, got = sys.argv[1], int(sys.argv[2]), (sys.argv[3:] or [""])[0], collections.defaultdict(collections.Counter)
    test = Page(browser, "shell"); ours = mcp.FULL
    if fault: mcp.FULL = ours.with_name(f"at-full-{fault}.exe"); assert mcp.FULL.exists()
    try:
        test.c = mcp.start(full=True); k = 0
        for by in ("cover", "tab"):
            if by == "tab":
                test.c = mcp.start(full=True); subprocess.run([here.ours[test.w.profile].args[0], f"--user-data-dir={test.w.profile}", test.w.url + "other"], timeout=20)
                until(lambda: title(test.h).startswith("Other tab"), 10, .1); test.c.act(test.app, ("click", "Shell")); until(lambda: title(test.h).startswith("Shell"), 5, .1)
            for framed in (True,) if fault else (False, True):
                for looks in (True, False):
                    row = f"by {by}, {'with a frame' if framed else 'no frame'}, {'look' if looks else 'step'}"
                    for _ in range(many):
                        k += 1; what = once(test, k, by, framed, looks); got[row][what] += 1; print(f"SHELL {k} {row}: {what}", flush=True)
    finally: mcp.stop(); mcp.FULL = ours; test.w.close()
    for row, g in got.items(): print(f"SUM {row}: {dict(g)}", flush=True)
    wrong = sum(n for g in got.values() for what, n in g.items() if what.startswith(("OLD", "WRONG")))
    filled = sum(g["right, as it had filled"] for row, g in got.items() if "no frame" in row); print(f"without a frame, told because it had filled: {filled}" + ("" if filled or fault else ". So this says nothing of whether such a page is new"), flush=True)
    if fault: wrong or bad(f"{fault} wasn't noticed, so this shows nothing")
    elif wrong: bad(f"{wrong} old or wrong")
    if not fault and any(sum(n for what, n in g.items() if what.startswith("right")) < many * .7 for g in got.values()): bad("too few rounds that count")
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
