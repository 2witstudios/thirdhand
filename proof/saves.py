"""What a bound Windows Forms field's app saves after our own hands typed in it, by the button, the menu and Ctrl+S, each 8 times, in the same call and in the next. Someone types in front."""
import collections, os, pathlib, sys, time
os.environ["PROOF_WINDOW"] = "ways"; sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent / "rivals")]
from run import HOSTED, App, Witness, here
from routes import TOOLS
here.put_away(*HOSTED); app, tool = App("winforms", witnessed=True), TOOLS["thirdhand-new"](); w = Witness(1); got, said, n = collections.defaultdict(collections.Counter), {}, 0
SAVES = {"the button": ("click", "Save"), "the menu": ("menu", "File > Save all"), "Ctrl+S": ("press", "ctrl+s")}
began = time.time()
try:
    time.sleep(1.5)
    for _ in range(8):
        for how, step in SAVES.items():
            for apart in (False, True):
                n += 1; city, before = f"Porto {n}", len(app.rows()); w.step(how)
                if apart: answer = tool.once(app, ("type", "City", city)) + "\n--\n" + tool.once(app, step)
                else: answer = tool.once(app, ("type", "City", city), step)
                end = time.time() + 1
                while not (rows := [r["value"] for r in app.rows()[before:] if r["what"] == "saved"]) and time.time() < end: time.sleep(.02)
                got[how, "in the next call" if apart else "in the same call"]["nothing was saved" if not rows else "the new text" if rows[-1] == city else "an old text"] += 1; said.setdefault((how, apart), answer); print(f"{time.time() - began:.0f} s {how}, apart {apart}: saved {rows[-1:]}, wanted {city}", flush=True)
    w.step("nothing"); time.sleep(.5); report = w.end()
finally: w.p.kill(); tool.close(); app.close()
print("| Saved by | | What was saved |\n|---|---|---|"); [print(f"| {how} | {when} | {dict(c)} |") for (how, when), c in got.items()]
print("lost of the person's:", collections.Counter(l["what"][:70] for l in report["lost"]).most_common(4) or "nothing", "of", report["did"]["keys"], "keys")
for (how, apart), a in said.items(): print(f"=== {how}, {'next call' if apart else 'same call'}\n{a[:700]}")
