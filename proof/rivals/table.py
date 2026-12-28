"""The table, made from the raw files: table.py RAW..."""
import collections, json, re, statistics, sys
from jobs import CLEAN, UNKNOWN, state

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
    """How many of the right ones were clean, and beside them those of which nobody knows. Those never count as clean."""
    of = [state(r) for r in runs if r["right"]]; return f"{of.count(CLEAN)}{f', and {of.count(UNKNOWN)} not known' * (UNKNOWN in of)}"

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

def cause(run):
    """Of a run that came out wrong: the last step it says failed, or the last message in an answer in JSON, or an error's line, or else how the answer ends."""
    text = run["answer"]; ours = [f for f in re.findall(r"(?mi)^.*\bfailed\b.*[:.].*$", text) if not re.match(r"\d+ steps?: ", f)]
    said = ours or re.findall(r'"message":\s*"((?:[^"\\]|\\.)*)"', text) or re.findall(r"(?m)^.*Error: .*$", text) or [text[-160:]]
    return said[-1].replace("\n", " ").replace("|", "/").strip()[:220]

def main(files):
    runs = [json.loads(l) for f in files for l in open(f, encoding="utf-8")]
    if len(files) > 1 and not all("commit" in r for r in runs): sys.exit("some of these records don't say what commit they were made on, so they can't be put together")
    runs = [r for r in runs if not r.get("past")]; groups = collections.OrderedDict()
    for r in runs: groups.setdefault(r["system"], collections.OrderedDict()).setdefault(r["job"], collections.OrderedDict()).setdefault(r["tool"], []).append(r)
    for system, jobs in groups.items():
        on = one_version(system, [r for r in runs if r["system"] == system])
        print(f"\n### {system}, commit {on}\n\n| Job | Tool | Right at the first try | Its time, median (longest), and calls | Right in the end | And clean | Time, median (longest) | Calls | Characters | Wanted to ask | The person lost, in how many runs |\n|---|---|---|---|---|---|---|---|---|---|---|")
        for job, tools in jobs.items():
            for tool, rs in tools.items():
                ms = [r["ms"] for r in rs]; mid = lambda k: round(statistics.median(r[k] for r in rs)); took = collections.Counter(k for r in rs for k in lost(r))
                why = all(r["unsuited"] for r in rs)
                print(f"| {job} | {tool} | {at_first(rs)} | {'not for this' if why else f'{sum(r['right'] for r in rs)} of {len(rs)}'} | {'-' if why else cleanly(rs)} | {mid('ms')} ({max(ms)}) ms | {mid('calls')} | {mid('characters')}{' and a picture' if mid('pictures') else ''} | {wanted(rs)} | {', '.join(f'{k}: {n}' for k, n in took.most_common()) or 'nothing'} |")
    wrong = [r for r in runs if not r["right"] and not r["unsuited"]]
    if wrong: print("\nWrong, each with what the tool said of it:\n"); [print(f"- {r['job']}, {r['tool']}, person {r['run']}: {cause(r)}") for r in wrong]
    print("\nVersions: " + "; ".join(sorted({f"{r['tool']} {r['version'].get('version')}" for r in runs})) + ".")

if __name__ == "__main__": main(sys.argv[1:])
