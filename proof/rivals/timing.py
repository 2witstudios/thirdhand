"""Never merged. What thirdhand's time goes on in a job: timing.py RAW TIMING JOB..."""
import collections, json, re, statistics, sys, tempfile
raw = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8")]; spans = [l.rstrip("\n").split("\t") for l in open(sys.argv[2] if sys.argv[2] != "-" else tempfile.gettempdir() + "/thirdhand-timing.txt", encoding="utf-8")]
calls, now = [], []
for d, a, b, what in spans:
    now.append((int(d), float(a), float(b), what))
    if d == "0": calls.append(now) if what == "act" else None; now = []
print(len(calls), "calls of act,", len(raw), "runs"); assert len(calls) == len(raw)
def alone(call):
    """Each span's time without that of the spans inside it, with its step and the span around it."""
    order = sorted(call, key=lambda s: (s[1], s[0])); out, stack, step = [], [], "before the first step"
    for d, a, b, what in order:
        while stack and stack[-1][0] >= d: stack.pop()
        if what.startswith("step "): step = what[5:]
        inside = sum(y - x for e, x, y, _ in call if e == d + 1 and x >= a and y <= b)
        out.append((step, " > ".join([s[1] for s in stack if s[1] != "act" and not s[1].startswith("step ")] + [what if not what.startswith("step ") else "the step's own"]), b - a - inside)); stack.append((d, what))
    return out
for job in sys.argv[3:]:
    runs = [(r, alone(c)) for r, c in zip(raw, calls) if r["job"] == job]
    print(f"\n## {job}: {[r['ms'] for r, _ in runs]} ms as called")
    total, times = collections.defaultdict(list), collections.defaultdict(list)
    for r, c in runs:
        t, n = collections.Counter(), collections.Counter()
        for i, (step, what, ms) in enumerate(c): t[what] += ms; n[what] += 1
        for k in t: total[k].append(t[k]); times[k].append(n[k])
    for k, v in sorted(total.items(), key=lambda kv: -sum(kv[1])):
        if sum(v) / len(runs) >= 2: print(f"{sum(v) / len(runs):7.0f} ms  {statistics.median(times[k]):4.0f} times  {k}")
    r, c = runs[len(runs) // 2]; by = collections.OrderedDict(); n = 0; last = None
    for step, what, ms in c: by.setdefault(step, collections.Counter())[re.sub(r"^.* > ", "", what) if "nap" not in what else what] += ms
    print("  one run, step by step:")
    for step, t in by.items(): print(f"    {step}: {sum(t.values()):.0f} ms:", ", ".join(f"{k} {v:.0f}" for k, v in t.most_common(6) if v >= 3))
