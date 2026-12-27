"""An agent works behind the witness, a simulated person at work.

  drive.py good RUNS [FIRST_SEED]   every run must leave the person undisturbed
  drive.py broken                   each build broken on purpose must be caught, for what is wrong with it
"""
import json, os, pathlib, subprocess, sys, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path.insert(0, str(ROOT / "bench"))
import here, mcp
from here import APP, OUT, WINDOWS
from mcp import Client, start

WITNESS = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", HERE / "target")) / ("release/witness" + ".exe" * WINDOWS)
STATE = OUT / "witness-form.json"
WANT = {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team yearly", "newsletter": True}
FORM = [("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "yearly"), ("click", "Plan"),
        ("click", "Newsletter"), ("click", "Continue"), ("wait", "Create customer"), ("click", "Create customer")]
# What the prototype may do. The keyboard goes to an app while it has a pop-up open, and that is how the prototype chooses there.
FRONT_MS, KEYBOARD_MS = 0, 100 if WINDOWS else 1000
CAUGHT_BY = {"front": "had the front", "menu": "had a menu open", "clipboard": "the clipboard was written", "pointer": "the pointer went to"}


class Witness:
    def __init__(self, seed):
        self.p = subprocess.Popen([WITNESS, "--seed", str(seed), "--front", str(FRONT_MS), "--keyboard", str(KEYBOARD_MS)],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1)
        if self.p.stdout.readline() != "ready\n": sys.exit("the witness couldn't begin")
        self.rounds, self.report = threading.Event(), None; self.t = threading.Thread(target=self.listen); self.t.start()
    def listen(self):
        for line in self.p.stdout:
            if line == "round\n": self.rounds.set()
            else: self.report = json.loads(line)
    def step(self, name): self.p.stdin.write(name + "\n")
    def end(self):
        self.p.stdin.close(); self.t.join()
        return self.report or sys.exit("the witness ended without a report")


def fill_in_a_form(c, step):
    """One call for each step, so that a loss is put down to the right one."""
    step("open the form"); here.close(APP); STATE.unlink(missing_ok=True); here.app_up(APP, "form", STATE); end = time.time() + 15
    while not STATE.exists() or "button" not in c.look(APP)[1]:
        if time.time() > end: return "the form didn't open"
        time.sleep(.05)
    for s in FORM:
        step(" ".join(s[:2])); ok, out, _ = c.act(APP, s)
        if not ok: return f"{s}: {out[:300]}"
    got = json.loads(STATE.read_text("utf-8")); return None if got == WANT else f"the form holds {got}"


def run(c, seed):
    """The agent keeps at it until the person has done one of everything."""
    w = Witness(seed); forms, wrong = 0, []
    while not w.rounds.is_set():
        forms += 1
        if x := fill_in_a_form(c, w.step): wrong.append(x)
    w.step("nothing"); return w.end(), forms, wrong

def show(report):
    for b in report["borrowed"]: print(f"       {b['by']} had {'a menu open' if b['what'] == 'menu' else 'the ' + b['what']} for {b['ms']} ms, during: {b['during']}")
    for l in report["lost"][:12]: print(f"       LOST at {l['at_ms']} ms, during: {l['during']}: {l['what']}")

def good(runs, first):
    bad = 0; start(refuse_all=True); c = Client()
    for seed in range(first, first + runs):
        report, forms, wrong = run(c, seed); ok = report["ok"] and not wrong; bad += not ok
        print("ok  " if ok else "FAIL", f"seed {seed}: {forms} forms in {report['seconds']:.0f} s, {report['did']}, slowest {report['slowest_ms']} ms", *wrong, flush=True); show(report)
        if not ok: here.keep(f"seed-{seed}", report=report)
    return bad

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
    bad = broken() if sys.argv[1] == "broken" else good(int(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    here.close(APP); print(f"{bad} failed"); sys.exit(bool(bad))
