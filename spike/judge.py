"""What the raw data says. Opens nothing and measures nothing: `judge.py <folder>` works on any computer, on the files measure.py saved."""
import bisect, json, pathlib, random, sys
LIMIT = 1.10            # Rust may be this much slower than Swift
GROWTH = 1024 * 1024    # and may gain less than this over 10,000 reads

def p(xs, q): xs = sorted(xs); return xs[min(len(xs) - 1, int(q * len(xs)))]
def paired(data): n = min(map(len, data.values())); return {w: xs[:n] for w, xs in data.items()}, n
def ratio(xs, base, q, boots=1000):
    """How xs compares with base, and the 95% interval from resampling whole rounds."""
    rng, n, got = random.Random(1), len(xs), []
    for _ in range(boots): at = [rng.randrange(n) for _ in range(n)]; got.append(p([xs[i] for i in at], q) / p([base[i] for i in at], q))
    return p(xs, q) / p(base, q), p(got, .025), p(got, .975)
def verdict(lo, hi): return "within 10%" if hi <= LIMIT else "more than 10% slower" if lo > LIMIT else "open"
def speed(title, data, base="swift"):
    data, n = paired(data)
    if n < 5: return f"\n**{title}**: only {n} rounds, too few to judge."
    out = [f"\n**{title}** ({n} rounds)\n", "| | median ms | slowest 5% from, ms | median against " + base + " | slowest 5% against " + base + " |", "|---|---|---|---|---|"]
    for w, xs in data.items():
        cells = ["", ""] if w == base else [f"{r:.3f} ({lo:.3f} to {hi:.3f}): {verdict(lo, hi)}" for r, lo, hi in (ratio(xs, data[base], q) for q in (.5, .95))]
        out.append(f"| {w} | {p(xs, .5) / 1e6:.2f} | {p(xs, .95) / 1e6:.2f} | {cells[0]} | {cells[1]} |")
    return "\n".join(out)

def line(points):
    """The slope of a line through (reads, bytes), and its 95% interval: leaves out one tenth of the run at a time, as neighbours in time aren't independent."""
    def slope(ps):
        mx, my = sum(x for x, _ in ps) / len(ps), sum(y for _, y in ps) / len(ps); return sum((x - mx) * (y - my) for x, y in ps) / sum((x - mx) ** 2 for x, _ in ps)
    k, n = 10, len(points); all_, parts = slope(points), [slope(points[:i * n // k] + points[(i + 1) * n // k:]) for i in range(k)]; mean = sum(parts) / k
    half = 2.26 * ((k - 1) / k * sum((x - mean) ** 2 for x in parts)) ** .5; return all_, all_ - half, all_ + half
def growth(lo, hi): return "doesn't grow" if hi * 10_000 < GROWTH else "grows" if lo * 10_000 > GROWTH else "open"
def memory(result):
    """rows: [reads, footprint, live heap bytes, the app's footprint, ns a read]. The first tenth is warming up and is left out."""
    out = ["\n| | reads | live heap at start, end, KB | bytes a read (95%) | over 10,000 reads | footprint at start, end, KB | bytes a read (95%) | median ms a read | `leaks` | the app, start and end, KB |", "|" + "---|" * 10]
    for w, r in result.items():
        rows = r["rows"]; rows = rows[len(rows) // 10:]
        if len(rows) < 20: out.append(f"| {w} | too few samples: {len(rows)} |" + " |" * 8); continue
        heap, foot = line([(x[0], x[2]) for x in rows]), line([(x[0], x[1]) for x in rows]); kb = lambda i: f"{rows[0][i] / 1024:.0f}, {rows[-1][i] / 1024:.0f}"
        out.append(f"| {w} | {rows[-1][0]} | {kb(2)} | {heap[0]:.1f} ({heap[1]:.1f} to {heap[2]:.1f}) | {growth(*heap[1:])} | {kb(1)} | {foot[0]:.1f} ({foot[1]:.1f} to {foot[2]:.1f}) | {p([x[4] for x in rows], .5) / 1e6:.1f} | {r.get('leaks', 'not run')} | {kb(3)} |")
    return "\n".join(out)

def act(d):
    runs = d["runs"]; out = []
    for i, part in enumerate(["Set two fields and read them back", "Choose from a menu, until it has gone", "Press a button"]): out.append(speed(part, {w: [r[i] for r in v] for w, v in runs.items()}))
    for w, v in runs.items():
        ok = [r[3] for r in v if r[3] >= 0]
        if v: out.append(f"\n{w}: heard the change after its press {len(ok)} of {len(v)} times" + (f", median {p(ok, .5) / 1e6:.1f} ms (the app itself waits 250 ms)." if ok else "."))
    events, choices = d.get("menu events", []), sum(map(len, runs.values()))
    out.append("\nMenu events: " + ", ".join(f"{sum(e[1] == n for e in events)} {n}" for n in ("AXMenuOpened", "AXMenuClosed", "AXMenuItemSelected")) + f", from {d.get('choices', choices)} choices.")
    shut = [int(e[0]) for e in events if e[1] == "AXMenuClosed"]; lag = [min((s - r[5] for s in shut), key=abs) / 1e6 for v in runs.values() for r in v if shut]
    if lag: out.append(f"AXMenuClosed came {p(lag, .5):+.1f} ms from when the menu was seen to be gone (5% {p(lag, .05):+.1f}, 95% {p(lag, .95):+.1f}).")
    return "\n".join(out)

def events(name, d):
    """An event belongs to the last change before it."""
    changes, ears = sorted(d["changes"], key=lambda c: c[1]), d["events"]; at = [t for _, t in changes]; got = {e: [[] for _ in changes] for e in ears}
    for e, evs in ears.items():
        for ns, event, role, *_ in evs:
            i = bisect.bisect_right(at, int(ns)) - 1
            if i >= 0: got[e][i].append((int(ns) - at[i], f"{event[2:]} {role[2:].lower()}".strip()))
    out = [f"\n### {name}\n", "How many changes sent an event, the first one's median and slowest 5% in ms, and which events (how often, if not every time).\n", "| change | " + " | ".join(ears) + " |", "|---|" + "---|" * len(ears)]
    for k in sorted({k for k, _ in changes}, key=lambda k: (k.startswith("500"), k)):
        mine, cells = [i for i, c in enumerate(changes) if c[0] == k], []
        for e in ears:
            here = [got[e][i] for i in mine]; first = [min(x)[0] / 1e6 for x in here if x]; names = {}
            for x in here:
                for n in ([n for _, n in x] if k.startswith("500") else {n for _, n in x}): names[n] = names.get(n, 0) + 1
            top = sorted(names.items(), key=lambda x: -x[1])[:5]
            if k.startswith("500"): cells.append(f"{len(mine)} changes: " + (", ".join(f"{c} {n}" for n, c in top) or "**none**"))
            else: cells.append(f"{len(first)}/{len(mine)}" + (f", {p(first, .5):.1f}, {p(first, .95):.1f}: " + ", ".join(n + (f" ({c})" if c < len(mine) else "") for n, c in top) if first else ": **none**"))
        out.append(f"| {k} | " + " | ".join(cells) + " |")
    return "\n".join(out)

def calls(d):
    out = ["\n| | reads | calls | in calls, ms a read | outside them, ms a read | share outside |", "|---|---|---|---|---|---|"]
    for w, c in d.items():
        inside = sum(ns for _, ns in c["calls"].values()); out.append(f"| {w} | {c['reads']} | {', '.join(f'{k} {n}' for n, (k, _) in c['calls'].items() if k)} | {inside / c['reads'] / 1e6:.2f} | {(c['total'] - inside) / c['reads'] / 1e6:.2f} | {(c['total'] - inside) / c['total']:.1%} |")
    return "\n".join(out)
READS = {"warm": "Warm: one app, order shuffled each round", "processor": "Warm: the reader's own processor time", "control": "Warm, with Swift against itself and Rust through raw calls", "cold": "Cold reader: the first read of a new process", "cold app": "Cold app: the first read of a new copy of it"}
def reads(d): return "\n".join(speed(t, d[k]) for k, t in READS.items() if d.get(k) and all(d[k].values()))

def fresh(d):
    app = d["app"]; grown = [(b - a) / 12 / 1024 for a, b in app]
    return speed("Fresh: the second to sixth read of a copy of the app, both of the same copy", d["fresh"]) + (f"\n\nThe app itself grows by {p(grown, .5):.0f} KB a read (median of {len(app)} copies)." if app else "")
SHOW = {"fresh": fresh, "set": lambda d: speed("Set two fields and read them back, at most 42 reads of one copy of the app", d), "calls": calls, "read": reads, "act": act, "memory": memory}
def show(name, d): return events(name[7:], d) if name.startswith("events-") else SHOW[name](d)
if __name__ == "__main__":
    for f in sorted(pathlib.Path(sys.argv[1]).glob("*.json")):
        if f.stem in SHOW or f.stem.startswith("events-"): print(f"\n## {f.stem}\n{show(f.stem, json.loads(f.read_text()))}")
