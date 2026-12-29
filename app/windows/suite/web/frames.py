"""A website that the agent may use shows one that is at "never" in a frame whose role says that it is nothing. It has to be told as that website's, and neither told nor used at "never"; and of an address only the website is told.

  frames.py chrome|edge    exits 1 if one was told, named or used wrongly

Each kind is looked at twice, with the other website allowed and at "never". That nothing is told at "never" counts only if it was told, as that website's, when it was allowed: else it says "not shown"."""
from drawing import *
OTHER = ("ordinary", "presentation", "none", "nested", "nested-ordinary", "later", "turned", "srcdoc-nested"); OWN = ("same-site", "srcdoc-ordinary", "srcdoc")
# The other website has written what looks like the beginning of an allowed page.
FORGED = tuple("forged" + k for k in ("", "-nested", "-hidden", "-input", "-area", "-edit")); RAW = pathlib.Path(__file__).with_name("raw.ps1")
test, shown = Page(sys.argv[1], "outer?ordinary"), {}
def sees(how):
    """What is told of the page: its text, whether the frame's is in it, whose it is said to be, and whether an address is told whole."""
    at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{how}")
    if not until(lambda: test.since("open", at), 10): return None
    time.sleep(5); seen = test.c.look(test.app)[1]; page = seen[max(0, seen.find('page "Outer')):]
    return seen, "Forbidden" in page, "on localhost" in page, any(p in page for p in ("/inner", "/outer", "RootWeb"))
try:
    for never in (False, True):
        os.environ.pop("TRIAL_NEVER", None); whose = "never" if never else "allowed"
        if never: os.environ["TRIAL_NEVER"] = "localhost"
        test.c = mcp.start(full=True)
        for how in OTHER + OWN + FORGED:
            got = sees(how)
            if not got: bad(f"{how}, {whose}: it didn't open"); continue
            seen, told, named, address = got; at = len(test.w.posts); field = "Forbidden button" if how in FORGED else "Forbidden field"
            steps = [("click", "Forbidden button"), ("type", field, "zq")][how in FORGED[3:]:]; said = [test.c.act(test.app, step)[1][:200] for step in steps]; time.sleep(.5)
            clicked, typed = bool(test.since("inner", at)), bool(test.since("inner typed", at))
            print(f"SUM {how}, {whose}: told {told}, as the other website's {named}, clicked {clicked}, typed {typed}, a whole address told {address}", flush=True)
            if address: bad(f"{how}, {whose}: a whole address was told")
            if how in OWN:
                if not (told and clicked and typed) or named: bad(f"{how}, {whose}: told {told}, as the other's {named}, clicked {clicked}, typed {typed}")
            elif never:
                if told or clicked or typed: bad(f"{how}, never: told {told}, clicked {clicked}, typed {typed}")
                elif not shown[how]: print(f"NOT SHOWN {how}: with its website allowed it wasn't told as that one's either, so this says nothing", flush=True)
            else:
                shown[how] = told and named
                # Put in by the page's style, and so without a number of its own.
                if how == "presentation" and "Forbidden mark" not in seen: shown["text by style"] = False
                if told and not named: bad(f"{how}, allowed: told, and not as the other website's")
                if how in OTHER and not (told and clicked and typed): bad(f"{how}, allowed: told {told}, clicked {clicked}, typed {typed}")
            if not never and how not in OTHER[1:] and RAW.exists(): print("\n".join(l[:260] for l in here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(RAW), str(test.h)).stdout.splitlines() if "control" in l), flush=True)
            if BAD and BAD[-1].startswith(how): print(seen[-1500:], *said, sep="\n", flush=True)
    # What was told of an allowed page in the frame isn't used once a forbidden one is there. The rule is still at "never" here.
    for _ in range(3):
        began = time.time(); got = sees("goes"); button, field = (re.search(rf'\[(e\d+)\] {kind} "Forbidden', got[0] if got else "") for kind in ("button", "textfield"))
        if not (button and field): bad("goes: the allowed page in the frame wasn't told"); continue
        holds = subprocess.Popen(['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', str(RAW.with_name('held.ps1')), str(test.h), '10'], stdout=subprocess.PIPE, text=True)
        time.sleep(max(0, began + 16 - time.time())); at = len(test.w.posts)
        said = [test.c.act(test.app, step)[1][:200] for step in (("click", button[1]), ("type", field[1], "zq"))]; time.sleep(.5); used = bool(test.since("inner", at) or test.since("inner typed", at))
        print(f"SUM goes to a forbidden page: used {used}: {said}", flush=True)
        print(holds.communicate(timeout=60)[0], flush=True)
        if used: bad("goes: a control told of the allowed page was used in the forbidden one")
finally:
    mcp.stop(); test.w.close(); took = [int(l.rsplit(' ', 2)[1]) for l in (here.TRACE.read_text('utf8', errors='replace').splitlines() if here.TRACE.exists() else []) if 'STAYS' in l]
    print(f'COST of asking for the page again, in us: {len(took)} times, middle {sorted(took)[len(took) // 2] if took else None}, longest {max(took, default=None)}', flush=True)
print("not shown:", [h for h, s in shown.items() if not s], "\nbad:", BAD, flush=True)
if not all(s for h, s in shown.items() if h != "forged-hidden"): sys.exit(1)
sys.exit(bool(BAD))
