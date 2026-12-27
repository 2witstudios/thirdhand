"""How often each sign was there when a person switched, and when we did. Reads what `drive` and `watch` wrote."""
import re, sys
from collections import defaultdict

def lines(path):
    for l in open(path):
        t, _, what = l.strip().partition(" ")
        if re.fullmatch(r"[\d.]+", t): yield float(t), what

drive, watch = list(lines(sys.argv[1])), list(lines(sys.argv[2]))
print("\n".join(w for _, w in watch if w.startswith("may")), drive[0][1], sep="\n")
print("asking for the windows:", *[w for _, w in watch if w.startswith("COST")][:3], sep="\n  ")
floats = [(t, w.split()[1:]) for t, w in watch if w.startswith("FLOATS")]
steady = set.intersection(*[set(f) for _, f in floats]) if floats else set()
tries = [(t, w.split()[1:]) for t, w in drive if w.startswith("TRY")]
table = defaultdict(list)
for i, (t, (who, way)) in enumerate(tries):
    end = tries[i + 1][0] if i + 1 < len(tries) else 1e18
    came = next(((a, w) for a, w in watch if t < a < end and w.startswith("CAME com.apple.calculator")), None)
    if not came: table[who, way].append(None); continue
    at, w = came
    n = {k: float(v) for k, v in re.findall(r"(flags|down|up|click|held|took) ([\d.]+)", w)}
    # Every window that wasn't there all the time: when it was first and last seen before the app came.
    seen, gone = {}, {}
    for a, f in floats:
        if a > at: break
        now = {x.split("/")[0] for x in f if x not in steady}
        for x in now: seen.setdefault(x, a); gone.pop(x, None)
        for x in list(seen):
            if x not in now: gone.setdefault(x, a)
    recent = {x: round(at - gone[x]) if x in gone else "still" for x in seen if x not in gone or at - gone[x] < 1500}
    table[who, way].append((n, recent, [x for x in w.split("floats")[1].split() if x not in steady]))
for (who, way), rows in table.items():
    ok = [r for r in rows if r]
    print(f"\n== {who} {way}: {len(ok)} of {len(rows)} came")
    for n, recent, now in ok:
        print("  flags {flags:5.0f}  down {down:5.0f}  up {up:5.0f}  held {held:2.0f}  took {took:4.1f}".format(**n), " gone before:", recent, " there:", now)
