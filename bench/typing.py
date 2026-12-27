"""Someone types in the app in front while an agent fills in a form behind it. Neither may get the other's text.
Opens a window that takes the front and the keyboard: only for a machine nobody is using, so it runs in CI or with --nobody-here."""
import os, sys
from mcp import *
if not ("CI" in os.environ or "--nobody-here" in sys.argv): sys.exit("this takes the front and the keyboard. Run it in CI, or with --nobody-here")
STATE = OUT / "typing-state.json"; WANT = {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team yearly", "newsletter": True}
start(refuse_all=True); c = Client(); bad = []
def once(gap, pause, lead, seconds):
    subprocess.run(["pkill", "-x", "HandFixture"]); time.sleep(.3); STATE.unlink(missing_ok=True)
    subprocess.run(["open", "-g", "-n", str(FIXTURE), "--args", "form", str(STATE)]); end = time.time() + 15
    while not STATE.exists() or "button" not in c.look("HandFixture")[1]:
        if time.time() > end: sys.exit("the fixture didn't open: " + c.look("HandFixture")[1])
        time.sleep(.05)
    w = subprocess.Popen([ROOT / "build/witness", *map(str, (seconds, gap, pause))], stdout=subprocess.PIPE, text=True); w.stdout.readline(); time.sleep(lead)
    ok, out, ms = c.act("HandFixture", ("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "yearly"), ("click", "Newsletter"), ("click", "Continue"), ("wait", "Create customer"), ("click", "Create customer"))
    said, state = json.loads(w.stdout.readline()), json.loads(STATE.read_text()); return ok and state == WANT, said, state, ms, out
def check(name, runs, *how, keys):
    got = [once(*how) for _ in range(runs)]; typed = [g[1] for g in got]
    wrong, lost = [g for g in got if not g[0]], [t for t in typed if t["typed"] != t["arrived"]]; ok = not wrong and all(t["typed"] for t in typed) and (not keys or not lost)
    print("ok  " if ok else "FAIL", f"{name}: {runs - len(wrong)} of {runs} forms right, {runs - len(lost)} of {runs} times every key arrived ({sorted(g[3] for g in got)} ms)", flush=True)
    if not ok: bad.append(name); print("     saw:", [(g[2], g[1], g[4][:300]) for g in wrong[:2]] or lost[:2] or typed[:1])
check("typing with pauses", 5, .08, 1.6, 1, 6, keys=True)
check("typing without a pause", 5, .06, .06, 0, 2.5, keys=False)
subprocess.run(["pkill", "-x", "HandFixture"]); STATE.unlink(missing_ok=True); start(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
