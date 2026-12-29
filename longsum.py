import collections, statistics, sys
all = collections.defaultdict(list); short = 0
for l in open("looks.txt", encoding="utf8"):
    name, ms, rows = l.split(); short += int(rows) < 250; all[name].append(float(ms))
for name, v in all.items(): v.sort(); print(f"TIME | {name} | {len(v)} first looks | median {statistics.median(v):.1f} ms | least {v[0]:.1f} | nine of ten within {v[int(len(v) * .9) - 1]:.1f} | most {v[-1]:.1f}")
more = statistics.median(all["mend"]) / statistics.median(all["main"]) - 1; print(f"TIME | with the mend {more:+.1%} | looks that didn't have the new page: {short}")
sys.exit(more > .1 or short > 0 or min(map(len, all.values())) < 30)
