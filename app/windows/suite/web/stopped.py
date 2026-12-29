"""The browser itself hangs for a moment, just as a page of it is seen again. UI Automation can then give the page's window as if there were nothing in it, and nothing is what a new page
has. The page is an old one: it became another while its window was minimised, and its script is busy for 2.5 s once it is seen.

  stopped.py chrome|edge ROUNDS [FAULT]    exits 1 if a look was old. FAULT: with at-full-FAULT.exe, which has to turn this red, or it says that it never came about"""
from drawing import *
process = ctypes.windll.kernel32; process.OpenProcess.restype = H

def hang(pid, seconds):
    h = H(process.OpenProcess(0x0800, False, pid)); ctypes.windll.ntdll.NtSuspendProcess(h)
    try: time.sleep(seconds)
    finally: ctypes.windll.ntdll.NtResumeProcess(h); process.CloseHandle(h)

if __name__ == "__main__":
    if not here.CI: raise SystemExit("this stops a browser. Run it in CI")
    browser, many, fault, got = sys.argv[1], int(sys.argv[2]), (sys.argv[3:] or [""])[0], collections.defaultdict(collections.Counter); test = Page(browser, "undrawn"); ours = mcp.FULL
    if fault: mcp.FULL = ours.with_name(f"at-full-{fault}.exe"); assert mcp.FULL.exists()
    try:
        test.c = mcp.start(full=True)
        for k in range(many):
            seconds, before = (.5, 1, 2)[k % 3], k // 3 % 2; row = f"stopped for {seconds} s, {'just before' if before else 'just after'} the look began"; test.slow = 0
            if not test.changes() or not test.known(): got[row]["didn't come about"] += 1; continue
            u.ShowWindow(H(test.h), 7); until(lambda: not drawn(test.h), 5); test.slow = 2500; test.changes(); u.ShowWindow(H(test.h), 4)
            if not until(lambda: drawn(test.h), 5, .001): got[row]["didn't come about"] += 1; continue
            stop = threading.Thread(target=hang, args=(test.w.pid, seconds)); out = []; look = threading.Thread(target=lambda: out.append(test.c.look(test.app)))
            for one in (stop, look) if before else (look, stop): one.start(); time.sleep(.003)
            stop.join(); look.join(); seen, ms = out[0][1:]; more = test.c.look(test.app)[1]; numbers = [test.number(s) for s in (seen, more)]
            what = "OLD" if test.n - 1 in numbers else "right" if test.n in numbers else "not told"; got[row][what] += 1; print(f"STOPPED {k}, {row}: {what} {numbers}, now {test.n}, {ms} ms", flush=True); test.slow = 0; time.sleep(2.5)
    finally: mcp.stop(); mcp.FULL = ours; test.w.close()
    for row, g in sorted(got.items()): print(f"SUM {row}: {dict(g)}", flush=True)
    old, none, all_ = (sum(g[what] for g in got.values()) for what in ("OLD", "not told", "right")); print(f"SUM: {old} old, {all_} right, {none} not told of {many}", flush=True)
    if fault: print(f"the fault {fault} was old {old} times" + ("" if old else ": it never came about"), flush=True)
    elif old: bad(f"{old} old")
    if sum(g["didn't come about"] for g in got.values()) > many * .3: bad("too few rounds that count")
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
