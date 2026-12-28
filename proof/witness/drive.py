"""An agent works behind the witness, a simulated person at work.

  drive.py good RUNS [FIRST_SEED] [--count-openings-only]   every run must leave the person undisturbed. With the last, how many keys
                                    all openings took together is said and not judged
  drive.py broken                   each build broken on purpose must be caught, for what is wrong with it
"""
import itertools, json, os, pathlib, subprocess, sys, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/apps")]
import here, mcp
from here import WINDOWS
from mcp import Client, start
from check import HOSTED, App

WITNESS = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", HERE / "target")) / ("release/witness" + ".exe" * WINDOWS)
FORM = [("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "Enterprise"), ("click", "Plan"),
        ("click", "Newsletter"), ("click", "Check"), ("wait", "All is well"), ("click", "Save")]
WANT = {"name": "Ada Lovelace", "email": "ada@example.com", "plan": "Enterprise", "newsletter": True}
# What the prototype may do. On a Mac an app's own list has to be opened to be read, and has the keyboard meanwhile: how long, how many
# keys one opening may take, and how many all of them together, for each opening. A page's list is never opened.
FRONT_MS, KEYBOARD_MS, KEYS, KEYS_ON_AVERAGE = (0, 100, 0, 0) if WINDOWS else (0, 400, 2, .2)
# In a longer time without a look, a list could open and shut and their windows come back, all unseen: some 100 ms. Such a run shows
# nothing either way. It is done again, and said; more than this many, and the machine can't be used to judge.
HELD_UP_MS, HELD_UP_RUNS = 100, 30
CAUGHT_BY = {"front": "had the front", "menu": "had a menu open", "clipboard": "the clipboard was written", "pointer": "the pointer went to"}


class Witness:
    def __init__(self, seed, writer=0, keys=KEYS, all_keys=False):
        self.p = subprocess.Popen([WITNESS, "--seed", str(seed), "--front", str(FRONT_MS), "--keyboard", str(KEYBOARD_MS), "--opening", str(keys), "--writer", str(writer), *["--all-keys"] * all_keys],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1)
        if self.p.stdout.readline() != "ready\n": sys.exit("the witness couldn't begin")
        self.rounds, self.report = threading.Event(), None; self.t = threading.Thread(target=self.listen, daemon=True); self.t.start()
    def listen(self):
        for line in self.p.stdout:
            if line == "round\n": self.rounds.set()
            else: self.report = json.loads(line)
    def step(self, name): self.p.stdin.write(name + "\n")
    def end(self):
        self.p.stdin.close(); self.t.join()
        return self.report or sys.exit("the witness ended without a report")


def remarks(step, out):
    """What thirdhand itself said of an opening goes into the record, beside what the person noticed."""
    for l in out.splitlines():
        if "was open for" in l or "not in the order" in l: step("thirdhand said: " + l.split(": ", 1)[-1][:300])

def fill_in_a_form(c, step):
    """One call for each step, so that a loss is put down to the right one."""
    step("open the form"); app = App("winforms" if WINDOWS else "appkit", witnessed=True)
    try:
        for s in FORM:
            step(" ".join(s[:2])); ok, out, _ = c.act(app.id, s); remarks(step, out)
            if not ok: return f"{s}: {out[:300]}"
        for r in app.rows():
            if r["what"] == "changed" and r["value"] not in WANT.values() and r["value"] != "Team": print(f"       NOT CLEAN, for a moment at least: {r['control']} was {r['value']!r}", flush=True)
        return None if app.told("saved", WANT) else f"the form was told {app.rows()[-8:]}"
    finally: step("close the form"); app.close()

def fill_in_a_page(c, step, page, i):
    """The same page again and again, with something else each time. Its answer is new each time too."""
    want = {**WANT, "name": f"Ada {i}", "plan": ("Team", "Enterprise", "Free")[i % 3], "newsletter": bool(i % 2)}
    for s in (("type", "Full name", want["name"]), ("type", "Email", want["email"]), ("choose", "Plan", want["plan"]), ("click", "Newsletter"), ("click", "Save")):
        step("in the page, " + " ".join(s[:2])); ok, out, _ = c.act(page.id, s)
        if not ok: return f"in the page, {s}: {out[:300]}"
    return None if page.told("saved", want) else f"the page was told {page.rows()[-8:]}"

def run(c, seed, page=None, times=itertools.count(1)):
    """The agent keeps at it until the person has done one of everything."""
    w = Witness(seed); forms, wrong = 0, []
    try:
        while not w.rounds.is_set():
            forms += 1
            if x := fill_in_a_page(c, w.step, page, next(times)) if page and forms % 2 else fill_in_a_form(c, w.step): wrong.append(x)
        w.step("nothing"); return w.end(), forms, wrong
    except BaseException: here.keep(f"stopped-seed-{seed}"); raise
    finally: w.p.kill()  # or it would go on typing, and keep whoever started us waiting

def lost_copies(n):
    """Said apart from the other keys: who loses one pastes the older text later, without noticing."""
    return f", {n} of them a Copy" if n else ""

def show(report):
    for o in report["openings"]: print(f"       {o['by']} had a list open for {o['ms']} ms{'' if o['seen'] else ' at most, while nobody looked'}, and it took {o['keys']} keys{lost_copies(o['copies'])}, during: {o['during']}")
    for x in report["said"]: print(f"       at {x[0]} ms {x[1]}")
    for b in report["borrowed"]: print(f"       {b['by']} had { {'menu': 'a menu open', 'window': 'a window over theirs', 'order': 'their windows in another order'}.get(b['what'], 'the ' + b['what']) } for {b['ms']} ms, during: {b['during']}")
    for l in report["lost"][:12]: print(f"       LOST at {l['at_ms']} ms, during: {l['during']}: {l['what']}")

def by_gap(report, gaps):
    """How many keys each opening took, apart for those in a full pause and in a short gap. thirdhand tells which once it is over."""
    for at, what in report["said"]:
        before = [o for o in report["openings"] if o["at_ms"] <= at]
        if "was open for" in what and before: gaps["took a short one" in what].append(before[-1])

def good(runs, first, judged):
    bad = 0; start(refuse_all=True); c = Client(); page = None if WINDOWS else App("web"); all, gaps = [], {True: [], False: []}
    seeds, held_up = iter(range(first, first + runs)), 0; seed = next(seeds)
    while seed is not None:
        report, forms, wrong = run(c, seed, page); ok = report["ok"] and not wrong
        # What never arrived is known from the person's own windows, however little was watched. So that counts all the same.
        if report["blind_ms"] > HELD_UP_MS and not wrong and not any("never arrived" in l["what"] for l in report["lost"]):
            held_up += 1; print(f"again seed {seed}: the watcher was held up for {report['blind_ms']} ms, so this run counts neither way", flush=True); show(report)
            if held_up > HELD_UP_RUNS: print("FAIL too many: this machine can't be used to judge"); bad += 1; break
            continue
        all += report["openings"]; by_gap(report, gaps); bad += not ok
        print("ok  " if ok else "FAIL", f"seed {seed}: {forms} forms in {report['seconds']:.0f} s, {report['did']}, slowest {report['slowest_ms']} ms, blind for {report['blind_ms']} ms at most", *wrong, flush=True); show(report)
        if not ok: here.keep(f"seed-{seed}", report=report)
        if bad == 3: print("three have failed: no need to go on"); break
        seed = next(seeds, None)
    if page: page.close()
    took = lambda some: f"{sum(o['keys'] for o in some)} keys, {sum(o['copies'] for o in some)} of them a Copy"
    keys, ms = sum(o["keys"] for o in all), [o["ms"] for o in all] or [0]; fine = keys <= KEYS_ON_AVERAGE * len(all)
    print("ok  " if fine else "FAIL" if judged else "over", f"lists were opened {len(all)} times, {max(ms)} ms at most, and took {took(all)}")
    for short, some in gaps.items(): print(f"     {len(some)} openings {'in a short gap, as no pause came within 10 s' if short else 'in a full pause'} took {took(some)}; {sum(o['keys'] > 0 for o in some)} of them took any")
    print(f"{held_up} more runs counted neither way: the watcher was held up for over {HELD_UP_MS} ms"); return bad + (judged and not fine)

def broken():
    bad = 0
    for name, words in CAUGHT_BY.items():
        at = ROOT / "build/broken" / name; here.BUNDLE = at / "thirdhand.app"
        here.BIN = mcp.BIN = at / "thirdhand.exe" if WINDOWS else here.BUNDLE / "Contents/MacOS/thirdhand"
        start(refuse_all=True); c = Client(); report, *_ = run(c, 1); c.close()
        subprocess.run([here.BIN, "quit"], capture_output=True)
        ok = not report["ok"] and any(words in l["what"] for l in report["lost"]); bad += not ok
        print("ok  " if ok else "FAIL", f"thirdhand with a broken {name} is caught", flush=True); show(report)
    return bad

if __name__ == "__main__":
    judged = "--count-openings-only" not in sys.argv; sys.argv = [a for a in sys.argv if a != "--count-openings-only"]
    if WINDOWS and here.CI: here.put_away(*HOSTED)  # a “copy” that reached its console, Ctrl+C there, would stop GitHub's agent, and the job could never end
    bad = broken() if sys.argv[1] == "broken" else good(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 1, judged)
    print(f"{bad} failed"); sys.exit(bool(bad))
