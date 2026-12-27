"""What could be seen when an app came forward: when a person called it, and when we brought it. `drive.txt watch.txt`"""
import re, sys
from collections import defaultdict

def lines(path):
    for l in open(path):
        t, _, what = l.strip().partition(" ")
        if re.fullmatch(r"[\d.]+", t): yield float(t), what

def switcher(windows): return sum(w.startswith("Dock/") for w in windows) > 1
def others(windows): return {w.split("/")[0] for w in windows if not w.startswith("Dock/")}

drive, watch = list(lines(sys.argv[1])), list(lines(sys.argv[2]))
print("\n".join(w for _, w in watch if w.startswith("may")), *[w for _, w in watch if w.startswith("COST")][:3], sep="\n")
print("not in front when it should be:", sum("NOT IN FRONT" in w for _, w in drive))
floats = [(t, w.split()[1:]) for t, w in watch if w.startswith("FLOATS")]
tries = [(t, w[4:]) for t, w in drive if w.startswith("TRY")]
rows, sums = [], defaultdict(lambda: defaultdict(int))
for i, (t, way) in enumerate(tries):
    end = tries[i + 1][0] if i + 1 < len(tries) else 1e18
    s = sums[way]
    s["tries"] += 1
    came = next(((a, w) for a, w in watch if t < a < end and w.startswith("CAME com.apple.calculator")), None)
    if not came: continue
    at, w = came
    n = {k: float(v) for k, v in re.findall(r"(flags|down|up|held) ([\d.]+)", w)}
    now = w.split("floats")[1].split()
    before = [(a, f) for a, f in floats if a < at]
    # A launcher's window: still there, or when it went.
    gone = min((at - before[k + 1][0] for k in range(len(before) - 1) if others(before[k][1]) - others(before[k + 1][1])), default=1e9)
    s["came"] += 1
    s["the switcher's window is there"] += switcher(now)
    for ms in (50, 100): s[f"Command and the like changed within {ms} ms, none held"] += n["flags"] < ms and n["held"] == 0
    s["a launcher's window is there"] += bool(others(now))
    for ms in (300, 1000): s[f"a launcher's window went within {ms} ms before"] += gone < ms and not others(now)
    rows.append(f"{way:18} flags {n['flags']:6.0f} down {n['down']:6.0f} held {n['held']:2.0f} switcher {switcher(now)} launcher {others(now) or '-'} went {gone if gone < 1e8 else -1:.0f}")
for way, s in sums.items(): print(f"\n== {way}", *[f"  {v:3}  {k}" for k, v in s.items()], sep="\n")
print("\n" + "\n".join(rows))
