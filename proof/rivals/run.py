"""The ten jobs, by each tool in turn, while the simulated person works in front.

  run.py RUNS JOB|all TOOL...     JOB can be several with " + " between them. RUNS is how many, or one part of them as 3-3; every run's calls, answers and records go to build/rivals/raw.jsonl
  --past-failures                 for finding faults, and never for the table: our two leave out a step that failed and go on with the next
"""
import itertools, json, pathlib, sys, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path[:0] = [str(HERE), str(ROOT / "proof/apps"), str(ROOT / "proof/witness")]
from check import SYSTEM, WINDOWS, App, HOSTED, here
from drive import Witness
from jobs import CLEAN, DIRTY, forms, state
from routes import JOBS, PAGES, TOOLS

RAW = ROOT / "build/rivals/raw.jsonl"
COMMIT = here.sh("git", "-C", ROOT, "rev-parse", "HEAD").stdout.strip()  # of the harness, and of what is built here: a table is of one

def right(job, app, answer):
    """By the app's own record, and for a question by the tool's answer too."""
    def told(what): return [r["control"] if what == "menu" else r["value"] for r in app.rows() if r["what"] == what]
    app.told({"far down a list": "selected", "menu bar": "menu", "a late answer": "answered", "a dialog": "renamed", "file picker": "attached", "radio of its own": "chosen"}.get(job, "saved"), seconds=1.5)
    if "form" in job: return told("saved") == [p for p, _ in forms(job)]
    if job == "a late answer": return len(told("answered")) == 1 and "All is well" in answer
    return told(*{"far down a list": ["selected"], "menu bar": ["menu"], "a dialog": ["renamed"], "file picker": ["attached"], "radio of its own": ["chosen"]}[job]) == {"far down a list": ["Parcel 1150"], "menu bar": ["Actions > Refresh"], "a dialog": ["Nova"], "file picker": [None], "radio of its own": ["Own two"]}[job]

def once(tool, job, seed):
    app = App(JOBS[job][WINDOWS], witnessed=True, page=PAGES.get(job, "page.html")); w = None
    try:
        tool.open(app); w = Witness(seed); time.sleep(1.5); s = tool.s; calls, characters, pictures = s.calls, s.characters, s.pictures
        w.step(job); tool.begin(); t = time.perf_counter(); answer = tool.do(job, app); ms = round((time.perf_counter() - t) * 1000)
        ok = right(job, app, answer); time.sleep(.5); w.step("nothing"); report = w.end()
        return {"system": SYSTEM, "commit": COMMIT, "tool": tool.name, "version": s.about["serverInfo"], "job": job, "run": seed, "right": ok, "unsuited": not ok and bool(tool.refusal) and tool.refusal in answer, "ms": ms, "calls": s.calls - calls, "first": tool.first, "characters": s.characters - characters,
                "past": getattr(tool, "past", False), "pictures": s.pictures - pictures, "answer": answer, "ways": tool.ways, "asked": tool.questions(), "trace": tool.trace(), "record": app.rows(), "person": report}
    finally: w and w.p.kill(); app.close()

def main(runs, jobs, names, past=False):
    """One job after another, and in each all the tools on one machine: hosted machines differ more in speed than some tools do."""
    RAW.parent.mkdir(parents=True, exist_ok=True); dirty = 0
    if WINDOWS: here.put_away(*HOSTED)
    with RAW.open("a", encoding="utf-8") as raw:
        for job, name in itertools.product(jobs, names):
            if TOOLS[name].only and job not in TOOLS[name].only: continue
            for seed in runs:
                # Started anew each time: what a tool left on the screen goes with its server, and isn't there when the next run begins.
                tool = TOOLS[name](); tool.past = past
                try: r = once(tool, job, seed)
                finally: tool.close()
                raw.write(json.dumps(r, ensure_ascii=False) + "\n"); raw.flush(); lost = r["person"]["lost"]
                print("right" + (f", but {state(r)}" if state(r) != CLEAN else "") if r["right"] else "won't" if r["unsuited"] else "WRONG", f"{tool.name}: {job}, {r['ms']} ms, {r['calls']} calls, {f'the first try {r['first']}' if r['first'] else 'one try'}, {r['characters']} characters; lost {len(lost)}", *r["ways"], *(f"ASKED {q}" for q in r["asked"]), *sorted({l['what'][:90] for l in lost})[:3], flush=True)
                if not r["right"]: print("      answer:", r["answer"][-900:].replace("\n", " | "), "\n      record:", str(r["record"][-6:])[:500], flush=True)
                dirty += name == "thirdhand-new" and state(r) == DIRTY
    if dirty: print(f"FAILED: in {dirty} runs of the new thirdhand something the person typed or clicked was in the app")
    return bool(dirty)  # of ours that is a fault, however the job ended. Of the others, and of the prototype that nothing is built on, it is only told

def numbers(runs):
    """5 is runs 1 to 5, and 3-4 is the third and fourth. The number is also the person's seed, so parts made on several machines add up to the same runs."""
    first, last = map(int, runs.split("-")) if "-" in runs else (1, int(runs)); return range(first, last + 1)

if __name__ == "__main__":
    past = "--past-failures" in sys.argv; runs, jobs, *names = [a for a in sys.argv[1:] if a != "--past-failures"]
    sys.exit(main(numbers(runs), JOBS if jobs == "all" else jobs.split(" + "), names, past))
