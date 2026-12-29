"""Trial: a step that needs the front, with the browser's address field, on a page that takes long to read. usage: front_time.py chrome|edge
Ours and main's program in turns, a big page and a small one, with the display on and off. The front is lent for 250 ms at most."""
from drawing import *
import clicks
BUILT, got = mcp.FULL.parent, collections.defaultdict(list)
try:
    for kind in ("heavy", "tiny"):
        test = Page(sys.argv[1], kind); person = clicks.Person()
        if not person.front(): bad("the person's window isn't in front")
        u.SetWindowPos(H(person.window), None, 960, 660, 60, 60, 0x14)
        for name in ("ours", "main") * 2:
            mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else "at-full-main.exe"); test.c = mcp.start(full=True)
            if not test.known(): bad(f"{name}, {kind}: the page wasn't told")
            for lit in (True, False) * 5:
                if not display(lit): print("the display didn't change", flush=True); continue
                time.sleep(3.3 if lit else 1); held = person.front() if lit else True; _, seen, look = test.c.look(test.app); _, _, small = test.c.look(test.app, filter="Address and search bar")
                done, said, step = test.c.act(test.app, ("click", "Address and search bar")); as_meant = DISPLAY[0] == (1 if lit else 0); why = "done" if done else " ".join(said.split())[:170]
                got[kind, name, "on" if lit else "off"].append((bool(done), look, small, step, why)); print(f"{kind} {name} display {'on' if lit else 'off'} (still so {as_meant}, theirs in front {held}): look {look} ms, by name {small} ms, step {step} ms: {why}", flush=True); time.sleep(.6)
        display(True); person.p.kill(); test.w.close()
finally:
    for row, all_ in got.items():
        print("SUM", *row, f"{sum(a[0] for a in all_)} of {len(all_)} done; look {statistics.median(a[1] for a in all_):.0f} ms, step {statistics.median(a[3] for a in all_):.0f} ms;", dict(collections.Counter(a[4][:110] for a in all_)), flush=True)
    mcp.stop()
os._exit(bool(BAD))
