"""One line for a turn: count.py N ARM < what the test said"""
import re, sys
n, arm = sys.argv[1:3]; t = [(m[1] == "true", m[2] == "true", m[3] == "true", int(m[4]) / 1000) for m in re.finditer(r"TRY \d+ theirs (\w+) ours (\w+) told (\w+) took (\d+)", sys.stdin.read())]
ours = sorted(x[3] for x in t if x[1] and not x[0])
print(f"TURN {n} {arm}: {len(t)} tries, {sum(x[1] for x in t)} ours, {sum(x[0] for x in t)} theirs, {sum(x[0] and x[2] for x in t)} of those told, {sum(x[0] and not x[2] for x in t)} UNTOLD, told without need {sum(x[2] and not x[0] for x in t)}; a key into ours, ms: middle {ours[len(ours)//2] if ours else '-'}, most {ours[-1] if ours else '-'}")
