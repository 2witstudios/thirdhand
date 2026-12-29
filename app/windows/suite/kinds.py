"""Trial: which keys would be refused only because Windows has to name the same control. Both answers are asked for, the old one decides, and each key is counted.
kinds.py wpf|winui|web ROUNDS [chrome|edge]"""
import collections, functools, os, pathlib, re, sys, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]); BROWSER = {"chrome": "Google/Chrome/Application/chrome.exe", "edge": "Microsoft/Edge/Application/msedge.exe"}.get((sys.argv + [""] * 4)[3])
SORTS = {50000: "Button", 50003: "ComboBox", 50004: "Edit", 50007: "ListItem", 50008: "List", 50016: "Spinner", 50019: "TabItem", 50025: "Custom", 50026: "Group", 50028: "DataGrid", 50029: "DataItem", 50030: "Document", 50033: "Pane"}
LETTERS, DOWN = ("a", "b", "a", "b"), ("down",) * 4
KINDS = {"web": {"Plain": LETTERS, "Area": LETTERS, "Editor": LETTERS, "Bare editor": LETTERS, "Choice": ("down", "down", "b", "g"), "City": ("a", "b", "down", "down", "a", "down"), "Fruits": DOWN, "Fruit 2": DOWN, "Sheet": ("right",) * 4, "Cell 2": ("right",) * 4, "Far field": LETTERS, "Address and search bar": ("a", "b", "down", "down", "c"), "Fill": ("end", "escape")},
    "wpf": {"Plain": LETTERS, "Town": ("a", "a", "l", "down", "down"), "Row two": DOWN, "Cell 2": ("f2", "a", "b", "tab", "right"), "Other 3": ("a", "b", "return", "down")},
    "winui": {"Plain": LETTERS, "Town": ("a", "a", "l", "down", "down"), "Suggest": ("a", "b", "down", "down", "c"), "Amount": ("1", "2", "up", "3", "down"), "Row two": DOWN}}[NAME]
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True)
if BROWSER: here.chrome_up = functools.partial(here.chrome_up, browser=BROWSER)
app = check.App(NAME, page="kinds.html"); web = NAME == "web"; person = None if web else clicks.Person(); all_, named, small, whole = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter), collections.defaultdict(list), collections.defaultdict(list)
def in_front():
    if web and not here.front_app().endswith(f" {app.id}"): clicks.bring(int(app.id)); time.sleep(3)
def tried(kind, target, keys):
    """One call after another, as an agent does that looks at each answer, and all of it in one call."""
    was = here.TRACE.stat().st_size if here.TRACE.exists() else 0; rows = len(app.rows()); said = []
    for steps in ([("click", target), *(("press", k) for k in keys)], *[[("press", k)] for k in keys]): said.append(c.act(app.id, *steps)[1])
    time.sleep(.2); lines = here.TRACE.read_bytes()[was:].decode("utf8", "replace").splitlines(); got = all_[kind]; got["asked for"] += 2 * len(keys)
    got["went"] += sum(l.endswith("a key goes") for l in lines); got["by its own window"] += sum(l.endswith("STILL by its window") for l in lines); got["arrived"] += sum(r["what"] == "key there" for r in app.rows()[rows:])
    for l in lines:
        if not (m := re.search(r"STILL claims (\w+) old (\w+) new (\w+) judged (\d+) named (\S+) small (\d+) whole (\d+) same number (\w+)", l)): continue
        claims, old, new, judged, at, few, much, number = m.groups(); small[kind].append(int(few) / 1000); whole[kind].append(int(much) / 1000); got["it said so itself" if claims == "true" else "Windows' word alone, as before"] += 1
        if old == "true" and new == "false": got["REFUSED ONLY BY THE NEW ONE"] += 1; at = re.sub(r"\D", "", at); named[kind][f"judged {SORTS.get(int(judged), judged)}, Windows names {SORTS.get(int(at or 0), at or 'nothing')}, the same number: {number}"] += 1
    return said
try:
    if person: person.front()
    in_front(); print(c.look(app.id)[1][:5000], flush=True)
    for n in range(ROUNDS):
        for kind, keys in KINDS.items():
            if kind == "Fill" and n < ROUNDS - 1: continue  # the page is a big one from then on
            in_front(); seen = c.look(app.id)[1]; ref = re.search(rf'\[(e\d+)\] [^\n"]*"{re.escape(kind)}[ "]', seen); said = tried(kind, ref[1] if ref else kind, keys)
            if n == 0: print(f"--- {kind} ({ref[0] if ref else 'not in the look'}):", *[re.findall(r"^\d+\. .{0,170}", s, re.M) for s in said], sep="\n    ", flush=True)
            if web and "Address" in kind:
                for k in (0x1B, 0x1B): [clicks.u.keybd_event(k, 0, f, 0) for f in (0, 2)]; time.sleep(.1)
                time.sleep(2.3)
finally: app.close(); person and person.p.kill(); mcp.stop()
for kind in KINDS: print(f"SUM {NAME} {BROWSER or ''} {kind}: {dict(all_[kind])} {dict(named[kind]) or ''}", flush=True)
mid = lambda x: f"middle {sorted(x)[len(x) // 2]:.1f}, longest {max(x):.1f} ms" if x else "none"; [print(f"TIME {NAME} {BROWSER or ''} {k}, {len(small[k])} times: number and sort alone {mid(small[k])}; with everything in it {mid(whole[k])}") for k in small]
