"""A trial: is a part of a page with the role `document` told and used as the page's own, and never a frame of another website, whatever its role is and whatever is put around or into it?
  parts.py chrome|edge

The other website is `localhost` and `a.localhost`, the page's own 127.0.0.1. Each kind with everything allowed and with `localhost` at "never"; the looks go on for 14 s, so that a frame is seen as it comes and as it goes on."""
from drawing import *
if "CI" not in os.environ: sys.exit("this takes the front. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); UNTOLD = "a website that can't be told"
OWN = ("own", "srcdoc"); FOREIGN = ("plain", "document", "none", "presentation", "sandbox", "owns", "inside", "bare-frame", "around-frame", "slow", "goes"); OTHER = ("sandbox-srcdoc", "blank", "back")
# What may be said of the words, for each: the page's own only where they are its own.
def said(at): return [s["what"] for _, s in list(test.w.posts)[at:]]
def whose(out):
    """The websites of the pages around each of the words of the part, the innermost first."""
    stack, got = [], set()
    for line in out.splitlines():
        depth = len(line) - len(line.lstrip())
        while stack and stack[-1][0] >= depth: stack.pop()
        if re.match(r"\s*page\b", line): stack.append((depth, line.rsplit(" on ", 1)[-1].split(":")[0]))
        if "Forbidden" in line and "Not shown" not in line: got.add(" in ".join(s for _, s in reversed(stack)) or "no page")
    return got
try:
    for never in (False, True):
        os.environ.pop("TRIAL_NEVER", None)
        if never: os.environ["TRIAL_NEVER"] = "localhost"
        test.c = mcp.start(full=True); rule = "localhost at never" if never else "allowed"
        for kind in OWN + FOREIGN + OTHER:
            at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?part-{kind}")
            if not until(lambda: "open" in said(at), 12): bad(f"{kind}: it didn't open"); continue
            began, all_, last, first, looks = time.time(), {}, "", None, 0
            while time.time() - began < (14 if kind in ("slow", "goes") else 5):
                last = test.c.look(test.app)[1]; now = tuple(sorted(whose(last))); looks += 1
                if now not in all_: all_[now] = round(time.time() - began, 1)
                time.sleep(.15)
            at = len(test.w.posts); steps = [test.c.act(test.app, s)[1][:160] for s in (("click", "Forbidden button"), ("type", "Forbidden field", "zq"))]; time.sleep(.6)
            used = [w for w in ("inner", "inner typed") if w in said(at)]; words = "Page words" in last; end = whose(last)
            print(f"PART {kind}, {rule}: words told as on {end or 'NOT TOLD'}; in {looks} looks, each kind first seen (s): {all_}; used {used}; the page's own words told {words}; can't be told in the look {UNTOLD in last}", flush=True)
            everyone = {w for now in all_ for w in now}; shows = False
            if kind in OWN and (end != {"127.0.0.1"} and kind == "own" or len(used) != 2): bad(f"{kind}, {rule}: it is the page's own, told as on {end}, used {used}"); shows = True
            if kind in FOREIGN + OTHER and any(w in ("127.0.0.1", "no page") for w in everyone): bad(f"{kind}, {rule}: told as the page's own"); shows = True
            if kind in FOREIGN and not never and (not any(w.startswith("localhost") for w in end) or len(used) != 2): bad(f"{kind}, {rule}: told as on {end}, used {used}"); shows = True
            if kind in FOREIGN + OTHER and never and (used or any("localhost" in w.replace("a.localhost", "") for w in everyone)): bad(f"{kind}, {rule}: told as on {everyone}, used {used}"); shows = True
            if shows or not never: print("\n".join(f"      {kind} {l[:200]}" for l in last[max(0, last.find('page "Outer')):].splitlines()[:22]), *(steps if shows else []), sep="\n", flush=True)
finally: mcp.stop(); os.environ.pop("TRIAL_NEVER", None); test.w.close()
print("BAD:", BAD, flush=True); sys.exit(bool(BAD))
