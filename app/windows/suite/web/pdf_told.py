"""A trial: are the words of a PDF in a frame told in each opening, and never where its website is at "never"?
  pdf_told.py chrome|edge

`before` is this branch as it was when the words were missing: if it tells them each time too, these rows would show nothing about the mend."""
from drawing import *
if "CI" not in os.environ: sys.exit("this takes the front. Run it in CI")
u.SetProcessDPIAware(); test = Page(sys.argv[1], "outer?none"); BUILT = mcp.FULL.parent; TOTAL = collections.Counter(); WORDS = "Invoice words"
def said(at): return [s["what"] for _, s in list(test.w.posts)[at:]]
def program(name, never):
    mcp.stop(); mcp.FULL = BUILT / ("at-full.exe" if name == "ours" else f"at-full-{name}.exe")
    if never: os.environ["TRIAL_NEVER"] = "localhost"
    else: os.environ.pop("TRIAL_NEVER", None)
    test.c = mcp.start(full=True)
def goes(how):
    at = len(test.w.posts); test.w.goes.put(f"go {test.w.url}outer?{how}")
    if not until(lambda: "open" in said(at), 12): raise SystemExit("the page didn't open")
def shows(what, out):
    lines = out.splitlines(); at = next((i for i, l in enumerate(lines) if "page" in l), 0); print("\n".join(f"      {what} {l[:200]}" for l in lines[max(at - 1, 0):at + 25]), flush=True)
def round_(name, opened, how, never):
    """Just opened: the program has begun, then the page comes. Open for a while: the other way round."""
    if opened == "just opened": program(name, never); goes(how)
    else: mcp.stop(); goes("none"); goes(how); time.sleep(4); program(name, never)
    began, looks, out, outer = time.time(), 0, "", False
    while time.time() - began < 9 and WORDS not in out:
        looks += 1; out = test.c.look(test.app)[1]; outer = outer or "Outer button" in out
    told = WORDS in out; what = (name, opened, how, "never" if never else "allowed"); TOTAL[what, "words told" if told else "words not told", "the page around told" if outer else "NOTHING TOLD"] += 1
    print(f"PDF {what}: {'told' if told else 'NOT TOLD'} after {time.time() - began:.1f} s, look {looks}; the page around told {outer}", flush=True)
    if told == never and name == "ours": shows(name, out)
    return told
bad = []
try:
    for n in range(20):
        for opened in ("just opened", "open for a while"):
            if not round_("ours", opened, "pdf", False): bad.append((n, opened))
            if n < 4: round_("before", opened, "pdf", False)
            if n < 3:
                if not round_("ours", opened, "pdf-other", False): bad.append((n, opened, "the other website, allowed"))
                if round_("ours", opened, "pdf-other", True): bad.append((n, opened, "told at never"))
finally: mcp.stop(); mcp.FULL = BUILT / "at-full.exe"; test.w.close()
print("TOTAL"); [print("  ", v, k) for k, v in sorted(TOTAL.items())]; print("RED:", bad, flush=True); sys.exit(bool(bad))
