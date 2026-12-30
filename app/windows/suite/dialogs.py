"""Counts keys that close an app's own dialog and are told as gone astray, and how long the front is lent for a key: dialogs.py ARM APP [ROUNDS]"""
import ctypes, os, pathlib, re, sys, time
os.environ["THIRDHAND_TRACE"] = "1"
import here, mcp
from order import switch_to, t, u
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
arm, name, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3]); SAID = "just as a key was sent"; u.GetShellWindow.restype = u.FindWindowW.restype = u.GetForegroundWindow.restype = t.HWND
c = mcp.start(full=True); closed = told = front = 0; first = ""
def title():
    b = ctypes.create_unicode_buffer(200); u.GetWindowTextW(t.HWND(u.GetForegroundWindow()), b, 200); return b.value
def to_desktop(): switch_to(u.GetShellWindow()); time.sleep(.3)
if name == "chrome":
    page = pathlib.Path(here.OUT / "ask.html"); page.write_text("<title>Asks 0</title><button onclick=\"setTimeout(()=>{confirm('Sure?');document.title='Asks '+(++n)},50)\">Ask</button><script>n=0</script>", "utf8")
    pid, _ = here.chrome_up(str(here.OUT / "profile"), page.as_uri()); time.sleep(5); a = str(pid()); chrome = lambda n: u.FindWindowW(None, f"Asks {n} - Google Chrome")
else: app = check.App(name); a = app.id
for n in range(rounds):
    to_desktop()
    if name == "chrome":
        main = chrome(n); c.act(a, ("click", "Ask")); time.sleep(.6); switch_to(main); time.sleep(2.4); was = title(); ok, out, _ = c.act(a, ("press", "return")); time.sleep(.6); done = bool(chrome(n + 1))
    else:
        c.act(a, ("click", "Rename…")); time.sleep(.5); box = u.FindWindowW(None, "Rename"); switch_to(box); time.sleep(2.4); was = title()
        ok, out, _ = c.act(a, ("type", "New name", f"Ida {n}"), ("press", "tab"), ("press", "space")); time.sleep(.4); done = not u.FindWindowW(None, "Rename")
        if not done: c.act(a, ("click", "Cancel")); time.sleep(.3)
    closed += done; told += SAID in out; front += was in ("Rename",) or name == "chrome"
    if SAID in out or not done: first = first or f"round {n}, in front was {was!r}, closed {done}: {out[:500]!r}"
print(f"DIALOG {arm} {name}: {rounds} rounds, in front {front}, closed by the key {closed}, told of a key gone astray {told}" + (f"\n   {first}" if first else ""), flush=True)
if name in ("wpf", "winforms"):
    loans = []; went = 0
    for n in range(rounds):
        to_desktop(); size = here.TRACE.stat().st_size; ok, out, _ = c.act(a, ("type", "Email", f"a{n}@example.com"), ("press", "end")); went += ok; time.sleep(.3); lent = None; last = None
        with open(here.TRACE, "rb") as f: f.seek(size); trace = f.read().decode("utf8", "replace")
        for l in trace.splitlines():
            if m := re.match(r"([\d.]+) the front: (lent|given back)", l):
                if m[2] == "lent": lent = float(m[1])
                elif lent: last = (float(m[1]) - lent) * 1000; lent = None
        if last is not None: loans.append(last)
    loans.sort(); print(f"LENT {arm} {name}: {len(loans)} loans for one key each, {went} keys done, ms: " + (f"middle {loans[len(loans) // 2]:.1f}, most {loans[-1]:.1f}" if loans else "none, " + trace[-400:]), flush=True)
mcp.stop()
if name == "chrome": here.chrome_down(str(here.OUT / "profile"))
else: app.close()
