"""What becomes of a page that can be written in as a whole: is it told as a page and with its website, does a "never" for that website hold, is it told old.

  writable.py chrome|edge    exits 1 if one was told, named or used wrongly, or told old"""
from drawing import *
KINDS = ("plain", "design", "body", "html", "frame", "role", "design-role"); test = Page(sys.argv[1], "writable?plain")
def goes(how):
    at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}writable?{how}"); fine = until(lambda: test.since("open", at), 10); time.sleep(4); return fine
def tries(how, whose):
    seen = test.c.look(test.app)[1]; print(f"WRITABLE {how}, {whose}, a look:\n{seen[:2500]}\n", flush=True)
    # Its field for text, if it is told as one. The browser's own address field is a textfield.
    areas = re.findall(r"\[(e\d+)\] textarea", seen); at = len(test.w.posts)
    for step in [("type", ref, "zq") for ref in areas[:2]] + [("click", "Pay")]:
        print(f"   {step}: {test.c.act(test.app, step)[1][:400]!r}", flush=True)
    time.sleep(.5); named, words, shut = " on 127.0.0.1" in seen, "Words 1" in seen, whose == "never"; used = bool(test.since("written", at) or test.since("pressed", at)); address = any(a in l for l in seen.splitlines() for a in ("writable?", "about:") if "Address and search bar" not in l)
    if not named or address or words == shut or used == shut: bad(f"{how}, {whose}: website named {named}, a whole address told {address}, told {words}, used {used}")
    print(f"SUM {how}, {whose}: website named {'on 127.0.0.1' in seen}, told as a page {bool(re.search(r'^ *(?:.e[0-9]+. )?page ', seen, re.M))}, words told {'Words 1' in seen}, areas {len(areas)}; written {bool(test.since('written', at))}, pressed {bool(test.since('pressed', at))}", flush=True)
try:
    for never in (False, True):
        os.environ.pop("TRIAL_NEVER", None)
        if never: os.environ["TRIAL_NEVER"] = "127.0.0.1"
        test.c = mcp.start(full=True)
        for how in KINDS:
            if not goes(how): print(how, "didn't open", flush=True); break
            tries(how, "never" if never else "allowed")
    os.environ.pop("TRIAL_NEVER"); test.c = mcp.start(full=True)
    for how in KINDS:
        got = collections.Counter()
        for k in range(4):
            goes(how); test.c.look(test.app); u.ShowWindow(H(test.h), 7); until(lambda: not drawn(test.h), 5); at = len(test.w.posts); test.w.goes.put("2 2000"); fine = until(lambda: test.since("changed", at), 5)
            u.ShowWindow(H(test.h), 4); until(lambda: drawn(test.h), 5, .001); seen = test.c.look(test.app)[1]; got["OLD" if "Words 1" in seen else "right" if "Words 2" in seen else "not told"] += fine; time.sleep(2)
        if got["OLD"] or got["right"] < 3: bad(f"{how}, back from minimised: {dict(got)}")
        print(f"SUM {how}, back from minimised with 2 s of work: {dict(got)}", flush=True)
finally: mcp.stop(); test.w.close()
print("bad:", BAD, flush=True); sys.exit(bool(BAD))
