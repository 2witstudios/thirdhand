"""The table, made from the raw files: table.py RAW..."""
import collections, json, statistics, sys
from jobs import clean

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

def wanted(runs):
    """How many questions to the person in all the runs. "-" where the runs didn't count them."""
    return sum(len(r["asked"]) for r in runs) if all("asked" in r for r in runs) else "-"

def at_first(runs):
    """How many were right without a second try, and what the first try took. "-" where the runs didn't note it."""
    if not all("first" in r for r in runs): return "- | -"
    firsts = [r["first"] or r for r in runs]; ms = [f["ms"] for f in firsts]
    return f"{sum(r['right'] and not r['first'] for r in runs)} of {len(runs)} | {round(statistics.median(ms))} ({max(ms)}) ms, {round(statistics.median(f['calls'] for f in firsts))}"

def main(files):
    runs = [json.loads(l) for f in files for l in open(f, encoding="utf-8")]; runs = [r for r in runs if not r.get("past")]; groups = collections.OrderedDict()
    for r in runs: groups.setdefault(r["system"], collections.OrderedDict()).setdefault(r["job"], collections.OrderedDict()).setdefault(r["tool"], []).append(r)
    for system, jobs in groups.items():
        print(f"\n### {system}\n\n| Job | Tool | Right at the first try | Its time, median (longest), and calls | Right in the end | And clean | Time, median (longest) | Calls | Characters | Wanted to ask | The person lost, in how many runs |\n|---|---|---|---|---|---|---|---|---|---|---|")
        for job, tools in jobs.items():
            for tool, rs in tools.items():
                ms = [r["ms"] for r in rs]; mid = lambda k: round(statistics.median(r[k] for r in rs)); took = collections.Counter(k for r in rs for k in lost(r))
                why = all(r["unsuited"] for r in rs)
                print(f"| {job} | {tool} | {at_first(rs)} | {'not for this' if why else f'{sum(r['right'] for r in rs)} of {len(rs)}'} | {'-' if why else sum(r['right'] and clean(r) for r in rs)} | {mid('ms')} ({max(ms)}) ms | {mid('calls')} | {mid('characters')}{' and a picture' if mid('pictures') else ''} | {wanted(rs)} | {', '.join(f'{k}: {n}' for k, n in took.most_common()) or 'nothing'} |")
    print("\nVersions: " + "; ".join(sorted({f"{r['tool']} {r['version'].get('version')}" for r in runs})) + ".")

if __name__ == "__main__": main(sys.argv[1:])
