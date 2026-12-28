"""Throwaway: does an open menu of the agent's window eat the first key of the person, who comes back to their own window of the same app with a click?
end_key.py menu|none ROUNDS"""
import collections, os, pathlib, sys, time
import here, mcp
from order import Order, t, u
from typist import click, find_field, shown, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
def tap(key, extended=0): u.keybd_event(key, u.MapVirtualKeyW(key, 0), extended, 0); u.keybd_event(key, u.MapVirtualKeyW(key, 0), extended | 2, 0)
c = mcp.start(full=True); app = check.App("winui"); order = Order(u.FindWindowW(None, "Proof winui")); seen = collections.Counter()
try:
    field = find_field(app)
    for n in range(int(sys.argv[2])):
        first = ("End", "letter")[n % 2]; order.leave()
        if sys.argv[1] == "menu":
            out = c.act(app.id, ("click", "Actions"))[1]
            if "Refresh" not in out: out = c.act(app.id, ("click", "Actions"))[1]
            if "Refresh" not in out: seen[first, "the menu wasn't open"] += 1; continue
        if title() != "Else": seen[first, "they weren't in their other window"] += 1; continue
        was = shown(app.rows()); click(*field); time.sleep(.05)
        tap(35, 1) if first == "End" else tap(66)
        time.sleep(.2); tap(67); time.sleep(.2); now = shown(app.rows()); got = "?"
        if first == "End": got = "at the end" if now == (was + "c")[-200:] else "elsewhere"
        else: got = "both" if now.count("bc") > was.count("bc") or len(now) == 200 and "bc" in now else "one is lost" if len(now) == len(was) + 1 else "?"
        seen[first, got] += 1
        if got not in ("at the end", "both"): print(f"{n} {first}: {got}: {was[-60:]!r} -> {now[-60:]!r}", flush=True)
        if len(now) > 150: click(*field); time.sleep(.2); u.keybd_event(0x11, 0, 0, 0); tap(65); u.keybd_event(0x11, 0, 2, 0); tap(8); time.sleep(.2); tap(65); tap(65); tap(65); time.sleep(.2)
finally: order.close(); app.close(); mcp.stop()
print(f"{sys.argv[1]}: {dict(seen)}")
