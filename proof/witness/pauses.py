"""How often people who are typing give a pause, and what opening a list in it would cost them. No window, no Mac: only timings.

  pauses.py KLICKE MIT        folders with the logs; either can be left out as -
  pauses.py --rhythm KLICKE   prints src/rhythm.rs, which the witness's writers type by

KLICKE: 500 of the 4,992 logs in WritingTask/keystrokelogs/csv, every ninth by name. People writing an essay. The KLiCKe corpus, MIT licence,
        Tian, Crossley and Van Waes, https://github.com/terryyutian/KLiCKe-Corpus
MIT:    the unpacked archive. People copying a text; only those without Parkinson's are read. neuroQWERTY MIT-CSXPD, ODC-By 1.0,
        Giancardo et al., doi 10.1038/srep34468, https://physionet.org/content/nqmitcsxpd/1.0.0/
Neither the texts nor anybody's own timings are kept here. What is comes from a hundred people each time.
"""
import csv, pathlib, re, sys, warnings
from multiprocessing import Pool
import numpy as np

PLAN = (pathlib.Path(__file__).parent / "src/plan.rs").read_text("utf-8")
WORDS = re.findall(r'"(\w+)"', re.search(r"const WORDS[^=]*=(.*?);", PLAN, re.S)[1])
HAND = 500   # before a click the hand is on its way: a guess, since neither set has the pointer's movement
LATE, TAKES, WORST = 30, 37, 105  # ms from the press until the list has the keys, how long it takes them, and the longest until all is back (FINDINGS.md)
FIRST, THEN = (1, 2, 3, 5, 10), 10  # seconds waited for 1.0 s, and after that for the shorter pause


class Rng:
    """As in plan.rs."""
    def __init__(self, seed): self.v = seed * 0x9E3779B97F4A7C15 % 2**64 | 1
    def within(self, a, b):
        self.v ^= self.v << 13 & 2**64 - 1; self.v ^= self.v >> 7; self.v ^= self.v << 17 & 2**64 - 1; return a + (self.v >> 16) % (b - a + 1)

def simulated(seed, minutes=10):
    """What the witness's person does: spells in which their hands are busy, as (from, to, whether it is a key), in ms."""
    r = Rng(seed); spells, t = [], 0
    def phrase():
        gaps = []
        for _ in range(r.within(2, 4)): gaps += [r.within(45, 150) for _ in WORDS[r.within(0, len(WORDS) - 1)]] + [r.within(60, 260)]
        return gaps
    def think(): return r.within(1200, 2600) if r.within(0, 2) == 0 else r.within(200, 900)
    for _ in range(4): r.within(20, 300), r.within(20, 180)
    others = ["click", "drag", "switch", "paste"]
    for i in (3, 2, 1): j = r.within(0, i); others[i], others[j] = others[j], others[i]
    others.insert(r.within(0, others.index("paste")), "copy"); todo = []
    for task in others: todo += [(phrase(), think()), (task, r.within(150, 700))]
    while t < minutes * 60000:
        task, after = todo.pop(0) if todo else (phrase(), think())
        if isinstance(task, list):
            for gap in task: t += gap; spells.append((t, t, True))
        elif task in ("copy", "paste"): spells.append((t, t, True))
        else: long = 360 if task == "drag" else 195; spells.append((t, t + long, False)); t += long
        t += after
    return spells

def spell(name, down, up):
    if re.search("click|mouse", name, re.I): return down - HAND, max(up, down), False
    return down, max(up, down) if re.match("shift|control|alt|meta|super", name, re.I) else down, True

def read(file):
    """A log of either set. A line that isn't one is left out."""
    with open(file, encoding="utf-8", errors="replace", newline="") as f:
        rows, spells = list(csv.reader(f)), []
    for r in rows:
        try: name, down, up = (r[6], float(r[3]), float(r[4])) if len(r) > 10 else (r[0], float(r[3]) * 1000, float(r[2]) * 1000)
        except (ValueError, IndexError): continue
        if down >= 0: spells.append(spell(name, down, up))
    return sorted(spells)

def judge(spells):
    """For an agent that comes at any moment while they are typing, so less than 1.0 s after their last key or click."""
    begin, end, key = [], [], []
    for a, b, k in spells:
        if begin and a < end[-1]: end[-1] = max(end[-1], b)
        else: begin.append(a); end.append(b); key.append(k)
    begin, end, key = np.array(begin, float), np.array(end, float), np.array(key)
    if len(begin) < 100: return None
    gap, by_key = begin[1:] - end[:-1], key[1:]
    came = np.arange(begin[0] + 1000, end[-1] - 25000, 100.); idle = came - end[np.searchsorted(begin, came, "right") - 1]
    out = {"in a pause already": np.mean(idle >= 1000)}; came = came[idle < 1000]
    if len(came) < 100: return None
    def pause(long, since):
        """The moment when their hands have been still for so long, and the time from there to their next key."""
        w = np.flatnonzero(gap >= long); j = np.minimum(np.searchsorted(begin[w + 1], since, "right"), len(w) - 1)
        at = np.maximum(end[w[j]] + long, since); there = begin[w[j] + 1] > since
        return np.where(there, at, np.inf), np.where(there & by_key[w[j]], begin[w[j] + 1] - at, np.inf)
    one, rest = pause(1000, came); one = (one - came) / 1000
    for s in (3, 5, 10): out[f"1.0 s within {s} s"] = np.mean(one <= s)
    out["0.35 s within 10 s"] = np.mean((pause(350, came)[0] - came) / 1000 <= 10)
    for long in (1000, 500, 350, 250, 150):
        left = (gap - long)[gap >= long]; k = by_key[gap >= long]; out[f"pauses a minute, {long}"] = len(left) / (end[-1] - begin[0]) * 60000
        out[f"lost, {long}"] = np.mean(k & (left > LATE) & (left <= LATE + TAKES)); out[f"lost at worst, {long}"] = np.mean(k & (left <= WORST))
    for first in FIRST:
        at, more = pause(350, came + first * 1000); at = (at - came) / 1000; soon, done = one <= first, at <= first + THEN
        took = np.where(soon, one, np.minimum(at, first + THEN)); left = np.where(soon, rest, np.where(done, more, np.inf))
        out[f"rule, {first}"] = np.array([took.mean(), np.quantile(took, .9), soon.mean(), np.mean(~soon & ~done), np.mean((left > LATE) & (left <= LATE + TAKES)), np.mean(left <= WORST)])
    keys = gap[key[1:] & key[:-1]]; out["between keys"] = np.median(keys[keys < 2000]); out["minutes"] = (end[-1] - begin[0]) / 60000
    return out

def plainly(spells, moments=400):
    """Two of the numbers again, by walking through the log ms by ms. It shares nothing with `judge`."""
    busy = np.zeros(int(max(b for _, b, _ in spells)) + 2, bool)
    for a, b, _ in spells: busy[max(0, int(a)):int(b) + 1] = True
    still = 0; idle = np.zeros(len(busy), int)
    for t, b in enumerate(busy): still = 0 if b else still + 1; idle[t] = still
    first = next(t for t, b in enumerate(busy) if b); r = np.random.default_rng(1); hits = []
    for t in r.integers(first + 1000, len(busy) - 25000, moments * 4):
        if idle[t] < 1000: hits.append(((idle[t:t + 5000] >= 1000).any(), (idle[t:t + 10000] >= 350).any()))
    return np.mean(hits, axis=0), len(hits)

CLASSES = (20, 90, 130, 170, 220, 300, 450, 1000, 3000)  # gaps between two keys, ms; a longer one counts as 3 s, since ours type on

def rhythm(logs):
    """Five kinds of writer, a hundred people in each, from those who pause least to those who pause most. Of each kind: how often a gap of one
    class follows one of another, everybody counting alike, and the quarters of each class. No smallest or largest value: that would be one person's."""
    with Pool(6) as p: people = [(j, s) for j, s in p.map(both, logs, chunksize=8) if j]
    kinds = []
    for part in np.array_split(np.argsort([j["1.0 s within 10 s"] for j, _ in people]), 5):
        n = len(CLASSES) - 1; follows = np.zeros((n, n)); every = [[] for _ in range(n)]
        for i in part:
            s = people[i][1]; g = np.clip([b[0] - a[1] for a, b in zip(s, s[1:]) if a[2] and b[2]], CLASSES[0], CLASSES[-1] - 1); c = np.searchsorted(CLASSES, g, "right") - 1
            t = np.zeros((n, n)); np.add.at(t, (c[:-1], c[1:]), 1); follows += t / t.sum()
            for k in range(n): every[k].append(g[c == k])
        kinds.append(([[round(x) for x in np.cumsum(row) / row.sum() * 1000] for row in follows], [[a, *(round(x) for x in np.quantile(np.concatenate(e), (.25, .5, .75))), b] for a, b, e in zip(CLASSES, CLASSES[1:], every)], len(part)))
    return kinds

def both(log): s = read(log); return judge(s), s

def person(a): return judge(read(a) if isinstance(a, str) else simulated(a))

def say(name, people):
    with Pool(6) as p: rs = [r for r in p.map(person, people, chunksize=4) if r]
    print(f"\n### {name}: {len(rs)} people, {sum(r['minutes'] for r in rs):.0f} minutes, {np.mean([r['between keys'] for r in rs]):.0f} ms between two keys\n")
    for k in ("in a pause already", "1.0 s within 3 s", "1.0 s within 5 s", "1.0 s within 10 s", "0.35 s within 10 s"):
        v = [r[k] * 100 for r in rs]; print(f"- {k}: {np.mean(v):.1f}%; the tenth of them with the fewest, at most {np.quantile(v, .1):.1f}%")
    print("\n| Pause | How many a minute | Keys lost in 100 openings | at worst |\n|---|---|---|---|")
    for l in (1000, 500, 350, 250, 150): print(f"| {l} ms |", " | ".join(f"{np.mean([r[k] for r in rs]) * f:.1f}" for k, f in ((f"pauses a minute, {l}", 1), (f"lost, {l}", 100), (f"lost at worst, {l}", 100))), "|")
    print("\n| 1.0 s for | Wait on average | 9 in 10 within | By 1.0 s | Not done | Keys lost in 100 | at worst |\n|---|---|---|---|---|---|---|")
    for f in FIRST: v = np.mean([r[f"rule, {f}"] for r in rs], axis=0); print(f"| {f} s | {v[0]:.1f} s | {v[1]:.1f} s | {v[2] * 100:.0f}% | {v[3] * 100:.1f}% | {v[4] * 100:.1f} | {v[5] * 100:.1f} |")

if __name__ == "__main__":
    warnings.simplefilter("ignore", RuntimeWarning)
    if sys.argv[1] == "--rhythm":
        kinds = rhythm(sorted(map(str, pathlib.Path(sys.argv[2]).rglob("*.csv"))))
        print("//! How people type who write an essay, in five kinds, from those who pause least to those who pause most. Made by\n//! `pauses.py --rhythm` from the timings in the KLiCKe corpus, whose licence is in `KLICKE-LICENSE`: "
              + f"{' + '.join(str(k[2]) for k in kinds)}\n//! people. Every number is of a whole kind, and none is anybody's own.\n")
        print("/// For each class of gap, how many in a thousand of those that follow it are of this class or one before.\npub type Follows = [[u64; 8]; 8];\n/// The bounds of each class and its quarters, in milliseconds.\npub type Gaps = [[u64; 5]; 8];\n")
        print("#[rustfmt::skip]\npub const KINDS: [(Follows, Gaps); 5] = ["); [print("    (" + str(f).replace("], [", "],\n      [") + ",\n     " + str(g).replace("], [", "],\n      [") + "),") for f, g, _ in kinds]; print("];"); sys.exit()
    klicke, mit = sys.argv[1:3]
    say("The five of the jobs", range(1, 6)); say("The witness's person, 200 seeds", range(1, 201))
    if klicke != "-": logs = sorted(map(str, pathlib.Path(klicke).rglob("*.csv"))); say("Writing an essay", logs)
    if mit != "-":
        well = {r[k] for t in pathlib.Path(mit).rglob("GT_*.csv") for r in csv.DictReader(t.open()) if r["gt"] == "False" for k in r if k.startswith("file_")}
        say("Copying a text", [str(f) for f in sorted(pathlib.Path(mit).rglob("data_*/*.csv")) if f.name in well])
    print("\nThe same by walking through it, 1.0 s within 5 s and 0.35 s within 10 s:")
    for one in [3, *([logs[0], logs[250]] if klicke != "-" else [])]:
        s = read(one) if isinstance(one, str) else simulated(one); j = judge(s); w, n = plainly(s)
        print(f"- {one if isinstance(one, int) else 'a writer'}: {w[0] * 100:.0f}% and {w[1] * 100:.0f}% of {n} moments, against {j['1.0 s within 5 s'] * 100:.0f}% and {j['0.35 s within 10 s'] * 100:.0f}%")
