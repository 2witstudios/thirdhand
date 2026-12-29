"""Trial: a field whose cursor comes only a while after the click, and a typing key right after that click in the same call. Would a rule refuse the key that looks at what has the cursor,
with a wait of 600 ms and without? Nothing is refused here: what would be is counted. late_cursor.py wpf|winui|web ROUNDS [chrome|edge]"""
import collections, functools, os, pathlib, re, subprocess, sys, threading, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME, ROUNDS, WAIT = sys.argv[1], int(sys.argv[2]), 600; BROWSER = {"chrome": "Google/Chrome/Application/chrome.exe", "edge": "Microsoft/Edge/Application/msedge.exe"}.get((sys.argv + [""] * 4)[3])
# What takes no text, by the agreed list. A page, a group, a cell and what draws itself can't be told.
NONE, TEXT = {"Button", "SplitButton", "Hyperlink", "TabItem", "CheckBox", "RadioButton", "MenuItem", "ListItem", "DataItem", "TreeItem"}, {"Edit", "ComboBox"}
POLL = r"""Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; $was = ''; [Console]::WriteLine('ready')
while ($true) { try { $c = [Windows.Automation.AutomationElement]::FocusedElement.Current; $now = "$($c.ControlType.ProgrammaticName -replace 'ControlType.')|$($c.Name)" } catch { $now = 'untold|' }
 if ($now -ne $was) { [Console]::WriteLine("$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())|$now"); $was = $now }; Start-Sleep -Milliseconds 5 }"""
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True)
if BROWSER: here.chrome_up = functools.partial(here.chrome_up, browser=BROWSER)
app = check.App(NAME, page="late.html"); web = NAME == "web"; person = None if web else clicks.Person()
polls = subprocess.Popen(["pwsh", "-NoProfile", "-Command", POLL], stdout=subprocess.PIPE, text=True); polls.stdout.readline(); seen = []; threading.Thread(target=lambda: seen.extend(l.strip().split("|", 2) for l in polls.stdout), daemon=True).start()
def in_front():
    if web and not here.front_app().endswith(f" {app.id}"): clicks.bring(int(app.id)); time.sleep(3)
def sort(kind): return "takes text" if kind in TEXT else "takes no text" if kind in NONE else "can't be told"
def at(ms):
    """What had the cursor then."""
    last = [s for s in seen if float(s[0]) <= ms]; return last[-1][1] if last else "untold"
all_, came_in = collections.defaultdict(collections.Counter), collections.defaultdict(list)
try:
    if person: person.front()
    for n in range(ROUNDS):
        for ms in (0, 100, 500, 2000):
            in_front(); field = f"Comes after {ms} ms"; c.act(app.id, ("click", "Before")); time.sleep(.4); rows, was = len(app.rows()), here.TRACE.stat().st_size if here.TRACE.exists() else 0; began = time.time() * 1000
            ok, out, took = c.act(app.id, ("click", field), ("press", "z")); time.sleep(max(.5, ms / 1000 + .5 - (time.time() - began / 1000)))
            lines = [l.split(" ", 1) for l in here.TRACE.read_bytes()[was:].decode("utf8", "replace").splitlines() if re.match(r"\d+\.\d+ ", l)]; went = [float(a) * 1000 for a, l in lines if l == "a key goes"]; judged = [float(a) * 1000 for a, l in lines if l.startswith("a key was judged")]
            there = [r["control"] for r in app.rows()[rows:] if r["what"] == "key there" and r["value"] in ("z", "Z")]; when = (went or judged or [None])[-1]
            text = next((float(s[0]) for s in seen if float(s[0]) >= began and s[1] in TEXT and field in s[2]), None); text and came_in[ms].append(round(text - began))
            if when is None: all_[ms]["no key was judged: " + (re.findall(r"^\d+\. (.{0,70})", out, re.M) or [out[:70]])[-1]] += 1
            else:
                had = sort(at(when)); without = had == "takes no text"; later = without and all(sort(at(when + w)) == "takes no text" for w in range(0, WAIT + 1, 10)); all_[ms][f"at the key: {had} ({at(when)})"] += 1; all_[ms]["REFUSED WITHOUT THE WAIT"] += without; all_[ms]["REFUSED WITH THE WAIT"] += later; all_[ms]["key landed in " + (there[0] if there else "nothing seen")] += 1
            print(f"   {ms} ms, {n}: the key {'went' if went else 'was judged' if judged else 'was never judged'} {round(when - began) if when else None} ms after the call began, the cursor was in the field after {round(text - began) if text else None} ms, landed in {there}; {took} ms; {[l[:150] for l in out.splitlines() if re.match(r'[0-9]+[.] ', l)]}", flush=True)
    if web:
        # A letter at a button, for a caller at Ask, whom every question is answered no: it has to be asked about, and doesn't go.
        c = mcp.start(asks=True); in_front(); c.act(app.id, ("click", "Before")); rows = len(app.rows()); ok, out, _ = c.act(app.id, ("press", "z")); time.sleep(.5)
        print(f"AT ASK, a letter at a button: went {any(r['what'] == 'key there' for r in app.rows()[rows:])}, worked {ok}: {out[:700]!r}", flush=True)
finally: polls.kill(); app.close(); person and person.p.kill(); mcp.stop()
for ms, got in sorted(all_.items()): print(f"SUM {NAME} {BROWSER or ''} {ms} ms, of {ROUNDS}: {dict(got)}; the cursor came after {sorted(came_in[ms])}", flush=True)
