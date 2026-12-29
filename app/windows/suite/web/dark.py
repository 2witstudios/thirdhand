"""With the display off a click in the browser's own address field needs the front. Whether the browser comes in time, with ours and with main's program in turns. A trial, not for main.

  dark.py chrome|edge ROUNDS [like]    `like`: as the row in undrawn.py does it, without a window over the browser, with one server for all rounds and a step that fails before"""
from drawing import *
u.GetForegroundWindow.restype = H
browser, many, got, late = sys.argv[1], int(sys.argv[2]), collections.defaultdict(collections.Counter), collections.defaultdict(list)
test = Page(browser, "tiny"); ours, main = mcp.FULL, mcp.FULL.with_name("at-full-before.exe"); assert main.exists(); FRONTS, ends = [], []
def watch():
    was = None
    while not ends:
        now = u.GetForegroundWindow()
        if now != was: FRONTS.append((time.perf_counter(), now)); was = now
        time.sleep(.001)
threading.Thread(target=watch, daemon=True).start()
def click(whose, state):
    before, at = u.GetForegroundWindow(), time.perf_counter(); fine, said, ms = test.c.act(test.app, ("click", "Address and search bar")); time.sleep(1.5)
    # Whose window had the front when, up to 1.5 s after the answer.
    seen = [f"{(when - at) * 1000:.0f}:{'browser' if w and pid_of(w) == test.w.pid else cls(w) if w else 'nobody'}" for when, w in FRONTS if when > at]
    row = f"{whose}, display {state}"; got[row]["was in front already" if before and pid_of(before) == test.w.pid else "worked" if fine else "didn't"] += 1; late[row].append(ms)
    print(f"{row}: {fine}, {ms} ms; before it {cls(before) if before else 'nobody'}; {' '.join(seen)}; {said[:170]!r}", flush=True)
def like():
    for whose, exe in (("ours", ours), ("main", main), ("ours", ours), ("main", main)):
        mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True); until(lambda: "Number" in test.c.look(test.app)[1], 10, .1)
        for k in range(many):
            click(whose, "on, like the row")
            if not display(False): print("the display didn't go off", flush=True); continue
            until(lambda: not drawn(test.h), 5); test.changes(); test.c.look(test.app); print("   a step before it:", test.c.act(test.app, ("click", "Option 9999"))[1][:160].__repr__(), flush=True)
            click(whose, "off, like the row"); print("   still off:", DISPLAY[0] == 0, flush=True); display(True); time.sleep(1)
try:
    if sys.argv[3:]: like()
    for k in range(0 if sys.argv[3:] else many):
        for whose, exe in (("ours", ours), ("main", main))[::1 if k % 2 else -1]:
            mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True); until(lambda: "Number" in test.c.look(test.app)[1], 10, .1); person = test.covers()
            try:
                click(whose, "on")
                person.kill(); person.wait(); person = test.covers()
                if not display(False): print("the display didn't go off", flush=True); continue
                time.sleep(1); test.c.look(test.app); click(whose, "off"); print("   still off:", DISPLAY[0] == 0, flush=True)
            finally: display(True); person.kill(); time.sleep(.5)
finally: ends.append(1); display(True); mcp.stop(); mcp.FULL = ours; test.w.close()
for row in sorted(got): print(f"SUM {row}: {dict(got[row])}, {sorted(late[row])} ms", flush=True)
