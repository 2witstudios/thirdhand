"""A link's page that comes late, as from a slow server, while the browser has a second window: no look in between may leave a page out without a word.

  late.py chrome|edge ROUNDS    exits 1 if a look had only the other window's page, or told the last page after the new one was open

The agent looks again and again, from before the link until the new page is told, so one of the looks has the change in it. The server takes a second: before it says anything,
or with half of the page there. Programs beside ours, `at-full-led.exe` and `at-full-loading.exe`, have a fault planted each, and have to turn this red."""
from drawing import *
LOADING = "The page is still loading, so not all of it is there."

def link(test, half, k, got, whose):
    if not test.changes() or not test.known(): got["doesn't count"] += 1; return print(f"   {whose}link {k}: the page before it isn't told", flush=True)
    at, was = len(test.w.posts), test.n; test.w.goes.put(f"go http://{('localhost', '127.0.0.1')[k % 2]}:{test.w.server.server_port}/{test.page}&{'half' if half else 'held'}={k}"); began = time.perf_counter(); test.n = 0
    while time.perf_counter() - began < 12:
        opened = bool(test.since("open", at)); _, seen, ms = test.c.look(test.app); told = sorted(int(n) for n in re.findall(r"Number (\d+)", seen))
        # Before it is open either of the two may be told, and after that only the new one.
        what = "right" if told == [0, 0] or told == [0, was] and not opened else "said to be loading" if told == [0] and LOADING in seen and not opened else "OLD" if told == [0, was] else "LEFT OUT"
        got[what] += 1
        if what not in ("right", "said to be loading"): sum(g["LEFT OUT"] for g in (got,)) < 3 and print(seen[:2500], flush=True); print(f"   {whose}link {k}, {'half' if half else 'held'}: {what} {told}, {round((time.perf_counter() - began) * 1000)} ms after the link, the look took {ms} ms, open before it {opened}: {' '.join(re.findall(r'A window of this app has no page[^.]*[.]', seen))!r}", flush=True)
        if opened and told == [0, 0]: got["links"] += 1; return
    got["never told"] += 1

if __name__ == "__main__":
    if not here.CI: raise SystemExit("this opens browsers. Run it in CI")
    browser, many, all_ = sys.argv[1], int(sys.argv[2]), collections.defaultdict(collections.Counter); test = Page(browser, "tiny"); ours, faults = mcp.FULL, [(name, exe) for name in ("led", "loading") if (exe := mcp.FULL.with_name(f"at-full-{name}.exe")).exists()]
    try:
        test.c = mcp.start(full=True)
        if not test.opens_another(): raise SystemExit(1)
        for whose, exe in [("", ours)] + [(f"PLANTED {name}, ", exe) for name, exe in faults]:
            mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True)
            for half in (False, True):
                for k in range(many): link(test, half, k, all_[whose, half], whose)
                print(f"LATE {whose}{'half of it there' if half else 'nothing there'}: {dict(all_[whose, half])}", flush=True)
    finally: mcp.stop(); mcp.FULL = ours; test.w.close()
    wrong = lambda whose: sum(g["LEFT OUT"] + g["OLD"] + g["never told"] for (w, _), g in all_.items() if w == whose)
    if wrong(""): bad(f"{wrong('')} looks were wrong")
    if any(all_["", half]["links"] < many * .8 for half in (False, True)): bad("too few links count")
    for name, _ in faults:
        if not wrong(f"PLANTED {name}, "): bad(f"the planted fault {name!r} wasn't noticed, so this shows nothing of it")
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
