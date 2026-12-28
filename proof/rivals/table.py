"""Every number in what is written about the runs, made from their records.

  table.py RAW...           the table of the jobs, printed
  table.py write PAGE...    puts the numbers into a page, between lines like <!-- table.py jobs windows.jsonl --> and <!-- end -->. Such a line names one of `BLOCKS` and files in results/
  table.py check PAGE...    fails if a page has other numbers there than the records give, or a number written by hand in a part about runs. Anywhere, in a second
"""
import collections, contextlib, io, json, pathlib, re, statistics, sys
from jobs import CLEAN, DIRTY, UNKNOWN, came_out, dirt, forms, listed, missing, set_off, state, whose

HERE = pathlib.Path(__file__).resolve().parent

def lost(run):
    """What the person lost, in a few words."""
    said = collections.Counter()
    for l in run["person"]["lost"]:
        w = l["what"]
        said["the front" if "had the front" in w else "its own pointer drawn over the screen" if w.startswith(("cua-driver", "Cua Driver")) else "a window over theirs" if "a window over" in w else "the order of their windows" if "in another order" in w else "a menu open" if "menu open" in w else "the keyboard" if "had the keyboard" in w
             else "clicks" if w.startswith(("“down", "“up")) else "keys" if w.startswith(("“key", "“copy", "“paste")) else "the clipboard" if "clipboard" in w else "the pointer" if "pointer" in w else w] += 1
    # The witness allows a list that has to be opened on a Mac a key or two. Here they count for every tool: the person did lose them.
    if any(o["keys"] for o in run["person"].get("openings", ())): said["keys, to a list it opened"] += 1
    return said

def cleanly(runs):
    """How many of the right ones were clean, and of how many nobody knows. Those never count as clean. Then those of which nobody knows whose doing they are: they aren't among the right ones."""
    of = [state(r) for r in runs if r["right"]]; return f"{of.count(CLEAN)} | {of.count(UNKNOWN)} | {sum(bool(r['whose']) for r in runs)}"

def wanted(runs):
    """How many questions to the person in all the runs. "-" where the runs didn't count them."""
    return sum(len(r["asked"]) for r in runs) if all("asked" in r for r in runs) else "-"

def at_first(runs):
    """How many were right without a second try, and what the first try took. "-" where the runs didn't note it."""
    if not all("first" in r for r in runs): return "- | -"
    firsts = [r["first"] or r for r in runs]; ms = [f["ms"] for f in firsts]
    return f"{sum(r['right'] and not r['first'] for r in runs)} of {len(runs)} | {round(statistics.median(ms))} ({max(ms)}) ms, {round(statistics.median(f['calls'] for f in firsts))}"

def one_version(system, runs):
    """What the runs of a system were made on. Runs of two versions are no five runs of anything."""
    for what, of in (("commits", {r.get("commit", "not noted") for r in runs}), *((f"versions of {t}", {r["version"].get("version") for r in runs if r["tool"] == t}) for t in {r["tool"] for r in runs})):
        if len(of) > 1: sys.exit(f"{system}: {what} {sorted(map(str, of))}. A table is of one")
    return runs[0].get("commit", "not noted")

LOOKS = {"find", "list-windows", "snapshot", "wait"}  # of agent-desktop's commands, those that only read

def results(text):
    """What agent-desktop said of each command, in order."""
    at, all_, read = 0, [], json.JSONDecoder()
    while (at := text.find("{", at)) >= 0:
        try: doc, at = read.raw_decode(text, at)
        except ValueError: at += 1; continue
        all_ += (doc.get("data") or {}).get("results", ())
    return all_

def last_answer(run):
    """What the tool said when it was last told to do something. An error that it got past before isn't its verdict, and neither is a look afterwards."""
    text, tool = run["answer"], run["tool"]
    if tool == "agent-desktop":
        did = [r for r in results(text) if r["command"] not in LOOKS]
        return "" if not did else f"{did[-1]['command']}: ok" if did[-1]["ok"] else f"{did[-1]['command']} ERROR: {did[-1]['error']['message']}"
    begins = {"thirdhand, new": r"\d+ steps?: ", "thirdhand, prototype": r"(?m)^step \d+ \("}.get(tool, r"run_steps: |input may have been sent|menu path segment")
    heads = [m.start() for m in re.finditer(begins, text)]
    return text[heads[-1]:] if heads else text

def person_s(key): return {"key  ": "their Space", "key Return": "their Return"}.get(key, "a click of theirs" if key.startswith("up") else f"their {key.removeprefix('key ').upper()}" if key.startswith("key ") else key)

def by_whom(row, key, ms): return f"{ms:.0f} ms after {person_s(key)}" if ms is not None else f"perhaps by {person_s(key)}"

def has(run):
    """What the app has instead of what was asked for."""
    if "form" not in run["job"]: return "In the app nothing came of it"
    saves = [r for r in run["record"] if r["what"] == "saved"]; want = [p for p, _ in forms(run["job"])]
    if not saves: return "Nothing was saved"
    if len(want) > 1: return f"Saved were {len({json.dumps(s['value']) for s in saves})} of {len(want)}"
    said = []
    for key, value in want[0].items():
        got = saves[-1]["value"].get(key)
        if got == value: continue
        change = [r for r in run["record"][:run["record"].index(saves[-1])] if r["what"] == "changed" and (r["control"] or "").lower() == key][-1:]; by = change and set_off(run, change[0])
        said.append(f"{key} {json.dumps(got)}" + (f", changed {by_whom(change[0], *by)}" if by else ""))
    return "Saved with " + ", ".join(said)

def cause(run):
    """Of a run that came out wrong: what the tool said last, and what the app has."""
    text = last_answer(run); wrong = re.findall(r"(?mi)^.*(?:\bFAILED: |\) failed: |\bERROR\b|may have been sent, but).*$", text)
    said = wrong[-1] if wrong else f"its last answer has no error: “{next(iter(text.strip().splitlines()), '')[:80]}”"
    if not wrong and "effect not verified" in text: said += ", each “effect not verified”"
    return f"{re.split('✅|window_id=', said)[0].replace('|', '/').strip()[:200]}. {has(run)}".replace("..", ".")

OUT = "Cua Driver, allowed the front"  # on the Mac: there our route gives the app the front and never gives it back, so what it costs the person says more about the route than about the tool

def load(files, out=False):
    """The runs of some files in results/, in order. Where a later file has a tool on the same system too, its runs replace all the earlier ones of it. `out` gives only those that no table has.
    Whether a run came out right is decided here, for all of them by the one rule, and not taken from what was noted then."""
    kept = {}
    for f in files:
        new = [{**(r := json.loads(l)), "from": pathlib.Path(f).stem, "unsuited": r["unsuited"] and "allowed the front" not in r["tool"],  # older records say so of a job it went on with in front
                 "tool": {"thirdhand": "thirdhand, prototype"}.get(r["tool"], r["tool"])} for l in open(f if pathlib.Path(f).exists() else HERE / "results" / f, encoding="utf-8")]; kept.update({(r["system"], r["tool"]): [] for r in new})
        for r in new: kept[r["system"], r["tool"]].append({**r, "whose": (doing := whose(r)), "right": not doing and came_out(r) is not None, "unsuited": r["unsuited"] and came_out(r) is None})
    runs = [r for rs in kept.values() for r in rs]
    # What a person loses is counted until the end of the round, which was sooner after the answer in the runs that don't note this.
    for (system,), rs in by(runs, "system").items():
        if len({r.get("settle") for r in rs}) > 1: sys.exit(f"{system}: some of these runs waited longer after the answer than others, so what the person lost can't be put into one table")
    return [r for r in runs if (r["tool"] == OUT and not r["system"].startswith("Windows")) == out]

def by(runs, *keys):
    of = collections.OrderedDict()
    for r in runs: of.setdefault(tuple(r[k] for k in keys), []).append(r)
    return of

def in_order(runs):
    """Jobs as in the README, and tools as they first come."""
    return sorted(runs, key=lambda r: (JOBS.index(r["job"]), FIRST.index(r["tool"]), r["run"]))

JOBS = ("form, native", "form, newer native", "form, Electron", "form, page", "far down a list", "menu bar", "a late answer", "a dialog", "file picker", "three forms", "radio of its own")

def jobs(runs):
    """Every job by every tool."""
    print("| Job | Tool | Right at the first try | Its time, median (longest), and calls | Right in the end | And clean | Not known if clean | Not known whose doing | Time, median (longest) | Calls | Characters | Wanted to ask | The person lost, in how many runs |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for (job, tool), rs in by(in_order(runs), "job", "tool").items():
        ms = [r["ms"] for r in rs]; mid = lambda k: round(statistics.median(r[k] for r in rs)); took = collections.Counter(k for r in rs for k in lost(r)); why = all(r["unsuited"] for r in rs)
        print(f"| {job} | {tool} | {at_first(rs)} | {'not for this' if why else f'{sum(r['right'] for r in rs)} of {len(rs)}'} | {'- | - | -' if why else cleanly(rs)} | {mid('ms')} ({max(ms)}) ms | {mid('calls')} | {mid('characters')}{' and a picture' if mid('pictures') else ''} | {wanted(rs)} | {', '.join(f'{k}: {n}' for k, n in took.most_common()) or 'nothing'} |")

def commit(runs): return runs[0]["commit"][:8] if "commit" in runs[0] else "not noted"

def many(n, what): return f"{n} {what}{'s' * (n != 1)}"

def made_on(runs):
    """What each tool's runs were made with. A table may be of several runs, so each says its own."""
    print("| Tool | Version | Records | Commit |\n|---|---|---|---|")
    for (tool, of), rs in by(runs, "tool", "from").items(): print(f"| {tool} | {rs[0]['version'].get('version')} | `{of}.jsonl` | {commit(rs)} |")

OVERLAY = ("cua-driver", "Cua Driver")  # its own pointer, drawn over the screen. It takes no key or click, and is told apart

def held(runs, what):
    """For how long all together, and how often, something of a tool's had it."""
    of = [b["ms"] for r in runs for b in r["person"]["borrowed"] if b["what"] == what and not b["by"].startswith(OVERLAY)]; return f"{sum(of) / 1000:.1f} s, {len(of)}×" if of else "never"

FIRST = ("thirdhand, new", "thirdhand, prototype", "Cua Driver", "Cua Driver, allowed the front", "agent-desktop", "Playwright MCP", "Playwright MCP, --headless")

def tools(runs):
    """Each tool over all its jobs."""
    print("| Tool | Jobs | Right in the end | And clean | Not known if clean | Not known whose doing | Not for this | Wrong | Keys the person lost | Of those, to an open list | Downs and ups of the mouse lost | The front was away, and how often | The app's window over theirs |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for (tool,), rs in sorted(by(runs, "tool").items(), key=lambda x: FIRST.index(x[0][0])):
        gone = [m for r in rs for m in missing(r["person"])]; mouse = sum(m.startswith(("down", "up")) for m in gone); taken = sum(listed(r["person"]) for r in rs)
        print(f"| {tool} | {len(rs)} | {sum(r['right'] for r in rs)} | {cleanly(rs)} | {sum(r['unsuited'] for r in rs)} | {'; '.join(f'{job}{f" ({n}×)" * (n > 1)}' for job, n in collections.Counter(r['job'] for r in in_order(rs) if not r['right'] and not r['unsuited'] and not r['whose']).items()) or '-'} | {len(gone) - mouse + taken} | {taken} | {mouse} | {held(rs, 'front')} | {held(rs, 'window')} |")

def wrong(runs):
    """Every run that came out wrong, with what the tool said last and what the app has."""
    of = [r for r in in_order(runs) if not r["right"] and not r["unsuited"] and not r["whose"]]
    for (job, tool, said), rs in by([{**r, "said": cause(r)} for r in of], "job", "tool", "said").items(): print(f"- {job}, {tool}, person {', '.join(str(r['run']) for r in rs)}: {said}")
    if not of: print("None.")

def unclean(runs):
    """Every run that came out right and wasn't clean, or of which nobody knows that or whose doing it is, and why."""
    of = [r for r in in_order(runs) if r["whose"] or r["right"] and state(r) != CLEAN]
    for r in of:
        gone, inside = missing(r["person"]), [x for x in dirt(r) if x["what"] not in ("mouse", "scroll", "key")]; mouse = sum(m.startswith(("down", "up")) for m in gone); saves = sum(x["what"] == "saved" for x in inside); fields = sorted({x["control"] for x in inside if x["what"] == "changed"})
        why = [f"{many(len(gone) - mouse, 'key')} missing"] * (len(gone) > mouse) + [f"{mouse} of the mouse (down or up) missing"] * bool(mouse) + [f"an open list took {many(listed(r['person']), 'key')}"] * bool(listed(r["person"])) + [f"something of theirs in {', '.join(fields)}"] * bool(fields) + [f"saved again, {saves}×"] * bool(saves)
        doing = list(dict.fromkeys(f"{'“' + row['control'].split(' > ')[-1] + '” was chosen' if row['what'] == 'menu' else row['control'] + (' was pressed' if row['what'] == 'saved' else ' was set')} {by_whom(row, *by)}" for row, *by in r["whose"]))
        print(f"- {r['job']}, {r['tool']}, person {r['run']}: " + (f"not known whose doing{', and not clean' * (state(r) == DIRTY)}. {', '.join(doing)}; " if doing else f"{state(r)}. ") + "; ".join(why))
    if not of: print("None.")

def taken_out(runs):
    """What no table has, and why: see `OUT`."""
    print("| Records | Commit | Jobs | Right in the end | And clean | Not known if clean | Not known whose doing | The front was away, and how often | Keys the person lost |\n|---|---|---|---|---|---|---|---|---|")
    for (of,), rs in by(runs, "from").items(): print(f"| `{of}.jsonl` | {commit(rs)} | {len(rs)} | {sum(r['right'] for r in rs)} | {cleanly(rs)} | {held(rs, 'front')} | {sum(listed(r['person']) + sum(not m.startswith(('down', 'up')) for m in missing(r['person'])) for r in rs)} |")

def lists(runs):
    """What it cost to open an app's own list, by the openings that the witness saw."""
    print("| Job | Tool | Right in the end | And clean | Not known if clean | Not known whose doing | Time, median (longest) | Openings seen | Keys lost, all | For each opening | Runs with something of theirs in a field | Times it had the front |\n|---|---|---|---|---|---|---|---|---|---|---|---|")
    def row(job, tool, rs):
        seen, keys = sum(len(r["person"]["openings"]) for r in rs), sum(listed(r["person"]) + sum(not m.startswith(("down", "up")) for m in missing(r["person"])) for r in rs); ms = [r["ms"] for r in rs]
        print(f"| {job} | {tool} | {sum(r['right'] for r in rs)} of {len(rs)} | {cleanly(rs)} | {statistics.median(ms) / 1000:.1f} ({max(ms) / 1000:.1f}) s | {seen} | {keys} | {f'{keys / seen:.2f}' if seen else '-'} | {sum(any(x['what'] == 'changed' for x in dirt(r)) for r in rs)} | {sum(b['what'] == 'front' for r in rs for b in r['person']['borrowed'])} |")
    for (job, tool), rs in by(in_order(runs), "job", "tool").items(): row(job, tool, rs)
    for (tool,), rs in by(runs, "tool").items(): row("both native ones", tool, [r for r in rs if r["job"] in ("form, native", "three forms")])

def ours_says(text): return ["SENT" in w for w in re.findall(r"(?m)^\d+\. (confirmed: (?!wait)|SENT, NOT CONFIRMED: )", text)]
def cua_says(text): return ["effect not verified" in l for l in re.findall(r"(?m)^\d+\. \w+ ok: .*", text)]
def desktop_says(text): return [r["data"]["disposition"]["delivery"] != "delivered_verified" for r in results(text) if r["ok"] and r["command"] not in LOOKS]
SAYS = {"thirdhand, new": ours_says, "Cua Driver": cua_says, "Cua Driver, allowed the front": cua_says, "agent-desktop": desktop_says}  # for each step that the tool says it did, whether it adds that it isn't sure of it. To look or to wait does nothing to the app

def sure(runs):
    """Of the steps a tool says it did, how often it told the agent that it doesn't know whether they took."""
    print("| System | Tool | Records | Steps it says it did | Of those, it said it wasn't sure | Share | Of those, in a job that came out right |\n|---|---|---|---|---|---|---|")
    for (system, tool), rs in sorted(by(runs, "system", "tool").items(), key=lambda x: (not x[0][0].startswith("Windows"), FIRST.index(x[0][1]))):
        if tool not in SAYS: continue
        said = [(unsure, r["right"]) for r in rs for unsure in SAYS[tool](r["answer"])]; not_sure = [right for unsure, right in said if unsure]
        print(f"| {system.split()[0]} | {tool} | {', '.join(f'`{f}.jsonl`' for f in dict.fromkeys(r['from'] for r in rs))} | {len(said)} | {len(not_sure)} | {pct(len(not_sure) / max(len(said), 1))}% | {sum(not_sure)} |")

def no_answer(runs):
    """How often the new thirdhand ended the native form with "The app doesn't answer."."""
    print("| Records | Commit | Single native forms | Of those, ended so |\n|---|---|---|---|"); of = [r for r in runs if r["tool"] == "thirdhand, new" and r["job"] == "form, native"]
    for (f,), rs in by(of, "from").items(): print(f"| `{f}.jsonl` | {commit(rs)} | {len(rs)} | {sum('The app doesn\'t answer.' in cause(r) for r in rs)} |")
    print(f"| all | | {len(of)} | {sum('The app doesn\'t answer.' in cause(r) for r in of)} |")

PAUSES = HERE.parent / "witness/pauses.json"  # made by pauses.py --sums, which says from what
def pct(v): return f"{v * 100:.0f}"

def pauses(of):
    """How often a pause comes, and what opening a list in it would cost."""
    who = [of[k] for k in ("writing", "copying", "the witness's person")]; print(f"| | Writing, {who[0]['people']} people | Copying, {who[1]['people']} people | Our simulated person |\n|---|---|---|---|")
    print("| 1.0 s comes within 3, 5, 10 s |", " | ".join(", ".join(pct(w["mean"][f"1.0 s within {s} s"]) for s in (3, 5, 10)) + "%" for w in who), "|")
    print("| for a tenth of them, 1.0 s comes within 10 s in less than |", " | ".join(pct(w["a tenth stay under"]["1.0 s within 10 s"]) + "%" for w in who), "|")
    print("| 0.35 s comes within 10 s |", " | ".join(f"{w['mean']['0.35 s within 10 s'] * 100:.1f}%" for w in who), "|")
    for ms in (1000, 350, 150): print(f"| Keys lost in 100 openings after {ms / 1000:g} s, and at worst |", " | ".join(f"{w['mean'][f'lost, {ms}'] * 100:.1f} ({w['mean'][f'lost at worst, {ms}'] * 100:.1f})" for w in who), "|")
    print("| Between two keys, median |", " | ".join(f"{w['mean']['between keys']:.0f} ms" for w in who), "|")
    print(f"\nWith each of the five persons of the jobs 1.0 s comes within 10 s for {pct(min(of['each of the five']))} to {pct(max(of['each of the five']))}% of the time.")

def first_wait(of):
    """What waiting longer for a whole pause buys, before a short one is taken. Writing, copying."""
    print("| 1.0 s for up to | Wait on average | 9 in 10 within | Keys lost in 100 openings |\n|---|---|---|---|"); who = [of["writing"]["mean"], of["copying"]["mean"]]
    for s in (10, 5, 3, 2): v = [w[f"rule, {s}"] for w in who]; print(f"| {s} s | {', '.join(f'{x[0]:.1f}' for x in v)} s | {', '.join(f'{x[1]:.1f}' for x in v)} s | {', '.join(f'{x[4] * 100:.1f}' for x in v)} |")

def lent(of):
    """How often a key starts while an app has the front for a moment."""
    print("| | No key or click for | A key starts within 50 ms | 100 ms | 235 ms | The agent waits on average | It gives up at 10 s | People with enough such pauses |\n|---|---|---|---|---|---|---|---|")
    for name in ("writing", "copying"):
        for long, v in of[name]["lent"].items():
            cell = lambda ms: "{:.1f}% ({:.1f})".format(*(x * 100 for x in v["a key within"][ms])) if v["a key within"][ms] and v["a key within"][ms][0] else "{:.1f}% of all pauses alike".format(v["all pauses alike"][ms] * 100)
            print(f"| {name} | {int(long) / 1000:g} s | {cell('50')} | {cell('100')} | {cell('235')} | {v['waits, s'][0]:.1f} s ({v['waits, s'][1]:.1f}) | {pct(v['gives up'][0])}% ({pct(v['gives up'][1])}) | {v['people with enough']} |")

OF_PAUSES = {"pauses": pauses, "first wait": first_wait, "front lent": lent}
BLOCKS = {"jobs": jobs, "tools": tools, "made on": made_on, "wrong": wrong, "not clean": unclean, "lists": lists, "sure": sure, "no answer": no_answer, "taken out": taken_out, **OF_PAUSES}
BLOCK = re.compile(r"(<!-- table\.py (" + "|".join(BLOCKS) + r")([^>]*?) -->\n)(.*?)(<!-- end -->)", re.S)

def filled(text):
    """The page, with every block as the records have it. A "/" between files keeps those before it apart from those after. "all" takes every run of all files, as "taken out" does, and otherwise a later file replaces a tool's runs in an earlier one."""
    def block(m):
        said = io.StringIO(); files = m[3].split()
        with contextlib.redirect_stdout(said):
            if m[2] in OF_PAUSES: BLOCKS[m[2]](json.loads(PAUSES.read_text("utf-8")))
            else: BLOCKS[m[2]]([r for r in ([r for f in files for r in load([f], True)] if m[2] == "taken out" else [r for f in files[1:] for r in load([f])] if files[0] == "all" else [r for part in " ".join(files).split(" / ") for r in load(part.split())]) if not r.get("past")])
        return f"{m[1]}\n{said.getvalue()}\n{m[5]}"
    return BLOCK.sub(block, text)

NUMBER = re.compile(r"\d|\b(?:none|once|twice|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve) (?:of|in|out of|times|runs|keys|clicks|openings)\b", re.I)
NO_RESULT = re.compile(r"\[[^\]]*\]\([^)]*\)|`[^`]*`|\d{4}-\d\d-\d\d|macOS \d+|#\d+|Windows Server \d+|\brun \d{11}|person 1\b|five (?:runs of each job|times each)|each job once|one of those", re.I)  # a link, a name, a day, a system, or how the runs were laid out: nothing that was counted

def check(page):
    """Whether a page's numbers are the records', and what of a run is written by hand all the same: in the parts about runs, between <!-- runs --> and <!-- end of runs -->."""
    text = page.read_text("utf-8"); bad = [f"{page.name}: a block isn't as the records have it. Run table.py write {page.name}"] * (filled(text) != text) + [f"{page.name}: no block"] * (not BLOCK.search(text))
    for part in re.findall(r"<!-- runs -->(.*?)<!-- end of runs -->", text, re.S):
        bad += [f"{page.name}: a number written by hand: {l.strip()[:160]}" for l in BLOCK.sub("", part).splitlines() if NUMBER.search(NO_RESULT.sub("", l))]
    return bad

def main(files):
    runs = [r for r in load(files) if not r.get("past")]
    if len(files) > 1 and not all("commit" in r for r in runs): sys.exit("some of these records don't say what commit they were made on, so they can't be put together")
    for (system,), rs in by(runs, "system").items():
        print(f"\n### {system}, commit {one_version(system, rs)}\n"); jobs(rs); print("\nWrong, each with what the tool said of it:\n"); wrong(rs); print("\nRight, and not clean:\n"); unclean(rs); print(); made_on(rs)

if __name__ == "__main__":
    if sys.argv[1:2] == ["write"]:
        for page in map(pathlib.Path, sys.argv[2:]): page.write_text(filled(page.read_text("utf-8")), "utf-8")
    elif sys.argv[1:2] == ["check"]: bad = [b for page in map(pathlib.Path, sys.argv[2:]) for b in check(page)]; print(*bad or ["the numbers are the records'"], sep="\n"); sys.exit(bool(bad))
    else: main(sys.argv[1:])
