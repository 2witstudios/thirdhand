"""A browser that has only just been opened, and that nobody has asked for a page before: how long its first look or step takes, and that it isn't told as it was before it was hidden. A trial, not for main.

  fresh.py chrome|edge ROUNDS [FAULT]    exits 1 if a page was old or a wrong button was pressed, or if too few were told. With at-full-FAULT.exe one has to be old or wrong

Each round has a browser and a thirdhand of its own. Half of the pages lie under a window of the person's, and become another while nobody sees them; the script of half of those is
busy for 2 s once they are seen. The page itself says what was pressed."""
from drawing import *
import mcp

class Fresh(Page):
    def over(self, person): u.SetWindowPos(H(person), H(-1), 40, 40, 940, 600, 0x10); return until(lambda: not drawn(self.h), 8)

if __name__ == "__main__":
    if not here.CI: raise SystemExit("this opens browsers. Run it in CI")
    browser, many, got, took = sys.argv[1], int(sys.argv[2]), collections.defaultdict(collections.Counter), collections.defaultdict(list)
    fault = sys.argv[3:]
    if fault: mcp.FULL = mcp.FULL.with_name(f"at-full-{fault[0]}.exe")
    for k in range(many):
        covered, slow, looks = k % 3 != 0, 2000 if k % 3 == 2 else 0, k // 3 % 2; row = f"{'covered' if covered else 'in sight'}, its script busy for {slow} ms, {'a look' if looks else 'a step'}"
        mcp.stop(); previews_end(); test = Fresh(browser, "undrawn"); person = None
        try:
            if not until(lambda: test.since("open", 0), 15): got[row]["doesn't count"] += 1; print("   the page didn't open", flush=True); continue
            if covered:
                person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); over = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
                if not test.over(over): got[row]["doesn't count"] += 1; print("   it is still drawn", flush=True); continue
            test.slow = slow
            if not test.changes(): got[row]["doesn't count"] += 1; print("   it didn't change", flush=True); continue
            test.c = mcp.start(full=True); at = len(test.w.posts); began = time.perf_counter()
            if looks: out = test.c.look(test.app)[1]; seen = test.number(out); what = "true" if seen == test.n else "not told" if seen is None else "OLD"
            else:
                # The button's old name, and then the one it has now.
                _, first, _ = test.c.act(test.app, ("click", f"Option {test.n - 1}")); wrong = until(lambda: test.since("pressed", at), .1); _, out, _ = test.c.act(test.app, ("click", f"Option {test.n}"))
                what = "WRONG PRESS" if wrong else "true" if until(lambda: test.since("pressed", at), 1) else "not pressed"
            ms = round((time.perf_counter() - began) * 1000); took[row].append(ms); got[row][what] += 1; print(f"FRESH {k}: {row}: {what}, {ms} ms", *([out[:500]] if what != "true" else []), flush=True)
        finally: person and person.kill(); mcp.stop(); test.w.close()
    for row, each_ in sorted(got.items()): print(f"FRESH {row}: {dict(each_)}, {sorted(took[row])} ms", flush=True)
    wrong = sum(wrong_of(g) for g in got.values()); right = sum(g["true"] for g in got.values()); quick = [ms for row, all_ in took.items() if "2000 ms" not in row for ms in all_]
    def middle(all_): return f"middle {sorted(all_)[len(all_) // 2]} ms, longest {max(all_)} ms, of {len(all_)}" if all_ else "none"
    print(f"SUM fresh: {wrong} wrong, {right} right of {many}; its script idle: {middle(quick)}; busy for 2 s: {middle([ms for row, all_ in took.items() if '2000 ms' in row for ms in all_])}", flush=True)
    if fault: mcp.FULL = mcp.FULL.with_name(f"at-full-{fault[0]}.exe")
    for k in range(many):
        covered, slow, looks = k % 3 != 0, 2000 if k % 3 == 2 else 0, k // 3 % 2; row = f"{'covered' if covered else 'in sight'}, its script busy for {slow} ms, {'a look' if looks else 'a step'}"
        mcp.stop(); previews_end(); test = Fresh(browser, "undrawn"); person = None
        try:
            if not until(lambda: test.since("open", 0), 15): got[row]["doesn't count"] += 1; print("   the page didn't open", flush=True); continue
            if covered:
                person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); over = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
                if not test.over(over): got[row]["doesn't count"] += 1; print("   it is still drawn", flush=True); continue
            test.slow = slow
            if not test.changes(): got[row]["doesn't count"] += 1; print("   it didn't change", flush=True); continue
            test.c = mcp.start(full=True); at = len(test.w.posts); began = time.perf_counter()
            if looks: out = test.c.look(test.app)[1]; seen = test.number(out); what = "true" if seen == test.n else "not told" if seen is None else "OLD"
            else:
                # The button's old name, and then the one it has now.
                _, first, _ = test.c.act(test.app, ("click", f"Option {test.n - 1}")); wrong = until(lambda: test.since("pressed", at), .1); _, out, _ = test.c.act(test.app, ("click", f"Option {test.n}"))
                what = "WRONG PRESS" if wrong else "true" if until(lambda: test.since("pressed", at), 1) else "not pressed"
            ms = round((time.perf_counter() - began) * 1000); took[row].append(ms); got[row][what] += 1; print(f"FRESH {k}: {row}: {what}, {ms} ms", *([out[:500]] if what != "true" else []), flush=True)
        finally: person and person.kill(); mcp.stop(); test.w.close()
    for row, each_ in sorted(got.items()): print(f"FRESH {row}: {dict(each_)}, {sorted(took[row])} ms", flush=True)
    wrong = sum(wrong_of(g) for g in got.values()); right = sum(g["true"] for g in got.values()); quick = [ms for row, all_ in took.items() if "2000 ms" not in row for ms in all_]
    print(f"SUM fresh: {wrong} wrong, {right} right of {many}; of {len(quick)} with an idle script {sum(ms < QUICK for ms in quick)} within {QUICK} ms", flush=True)
    if fault:
        if not wrong: bad(f"{fault[0]} wasn't noticed, so this shows nothing")
        print("bad:", BAD, flush=True); sys.exit(bool(BAD))
    if wrong: bad(f"{wrong} old or wrong")
    if right < many * .8: bad(f"only {right} of {many} were told or pressed")
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
