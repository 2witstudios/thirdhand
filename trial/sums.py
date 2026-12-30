"""What the rounds said, each version and browser by itself."""
import glob, os, re, statistics, sys
rounds = {}
for path in sorted(glob.glob(sys.argv[1] + "/*.txt")):
    version = os.path.basename(path).split("-")[1]
    now, all_, browser = None, [], None
    for line in open(path, errors="replace"):
        m = re.search(r"ASKS (\w+) ?(.*)", line)
        if not m:
            b = re.match(r"(ok|FAILED)\s+(Safari|Google Chrome)", line)
            if b:
                rounds.setdefault((version, b[2]), []).extend(all_)
                all_ = []
            continue
        kind, rest = m[1], m[2].split()
        if kind == "round":
            now = {"out": rest[0] == "true", "other": rest[1] == "true", "leases": []}
        elif now is None:
            continue
        elif kind == "came":
            now["leases"].append({"came": int(rest[0]) / 1000, "ok": rest[1]})
        elif kind == "end":
            now.update(failed=rest[0] == "true", pressed=rest[1] == "true", late=rest[2] == "true", text=" ".join(rest[3:]))
            all_.append(now)
            now = None
        elif now["leases"]:
            now["leases"][-1].setdefault(kind, []).append((int(rest[0]) / 1000, rest[1] if len(rest) > 1 else ""))


def two(all_):
    return f"median {statistics.median(all_):6.1f}, longest {max(all_):6.1f} ms ({len(all_)})" if all_ else "none"


for (version, browser), all_ in sorted(rounds.items(), key=lambda r: (r[0][1], r[0][0])):
    for out in (True, False):
        some = [r for r in all_ if r["out"] == out]
        clicks = [l for r in some for l in r["leases"] if "read" in l]
        print(f"== {browser}, {version}, {'out of the Dock' if out else 'in sight before'}: {len(some)} clicks, {sum(r['pressed'] for r in some)} pressed, "
              f"{sum(r['failed'] for r in some)} failed, {sum(r['late'] for r in some)} not enough time, {sum(r['other'] for r in some)} with another app in front before, "
              f"{sum(l['came'] > 2 for l in clicks)} times it had to come")
        print("   until it came   ", two([l["came"] for l in clicks]))
        print("   in front after  ", two([l["lease"][0][0] - l["came"] for l in clicks if "lease" in l]))
        print("   all of the 170  ", two([l["lease"][0][0] for l in clicks if "lease" in l]))
        for kind in ("read", "spent", "question"):
            print(f"   {kind:15} ", two([t for l in clicks for t, _ in l.get(kind, [])]))
        for r in some:
            if r["failed"] or not r["pressed"]:
                print("   FAILED BUT HEARD:" if r["failed"] and r["pressed"] else "   NOT:", r["leases"], r["text"][:260])
