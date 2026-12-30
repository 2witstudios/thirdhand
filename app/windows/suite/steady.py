"""The person types steadily in another app and never leaves it, while an agent presses keys in an app behind. How many of those keys are told as gone
astray, though nobody switched, and how long each takes: steady.py ARM APP [KEYS]"""
import collections, os, pathlib, sys, time
os.environ["THIRDHAND_TRACE"] = "1"
import here, mcp
from order import Order, switch_to, t, u
from typist import Person, title
sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
arm, name, keys = sys.argv[1], sys.argv[2], int(sys.argv[3]); SAID = "just as a key was sent"
c = mcp.start(full=True); app = check.App(name); a = app.id; order = Order(u.FindWindowW(None, f"Proof {name}"))
names = {order.agents: "agent's", order.other: "theirs", order.third: "third"}; print("windows:", names, flush=True)
def zs(): return sum(r["what"] == "changed" and r["control"] == "Full name" for r in app.rows())
for how, tries in (("typing", keys), ("quiet", keys // 4)):
    order.leave(); time.sleep(2.4); began = title(); person = Person() if how == "typing" else None; time.sleep(.5)
    told = done = came = lent = 0; ms, ends, shown = [], collections.Counter(), []
    for n in range(tries):
        had, size = zs(), here.TRACE.stat().st_size; ok, out, took = c.act(a, ("click", "Full name"), ("press", "z")); time.sleep(.15)
        with open(here.TRACE, "rb") as f: f.seek(size); trace = f.read().decode("utf8", "replace")
        came += zs() > had; done += ok; told += SAID in out; ms.append(took); lent += "the front: lent" in trace
        if SAID in out: shown.append(next((l for l in trace.splitlines() if "ASTRAY" in l), "no line"))
        elif not ok: ends[out.splitlines()[1][:140] if "\n" in out else out[:140]] += 1
    if person: person.stop()
    ms.sort(); print(f"STEADY {arm} {name} {how}: {tries} keys, lent the front {lent}, done {done}, arrived {came}, TOLD AS ASTRAY {told}; ms: middle {ms[len(ms) // 2]:.0f}, nine in ten under {ms[len(ms) * 9 // 10]:.0f}, most {ms[-1]:.0f}; in front at the start {began!r}" + (f"; what was in front: {dict(person.front)}, letters {len(person.typed)}" if person else ""), flush=True)
    for w, k in ends.most_common(3): print(f"   {k} not done: {w!r}", flush=True)
    for l in shown[:4]: print("   told:", l[:400], flush=True)
order.close(); mcp.stop(); app.close()
