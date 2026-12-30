"""Measures: the person types in the agent's window as a dialog of it opens, and types on while the agent works in the dialog.   typeson.py APP [ROUNDS]"""
import collections, ctypes, os, pathlib, sys, time
import here, mcp, typist
from order import switch_to, t, u
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
class Person(typist.Person):
    def __init__(self, letters): self.letters = letters; super().__init__()
    def run(self):
        while self.on:
            letter = self.letters[len(self.typed) % len(self.letters)]; key = ord(letter.upper()); self.typed += letter
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0)
            for _ in range(10): self.front[typist.title()] += 1; time.sleep(.006)
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10
c = mcp.start(full=True); app = check.App(NAME); main = u.FindWindowW(None, f"Proof {NAME}"); seen = collections.Counter(); shell = u.FindWindowW("Shell_TrayWnd", None)  # another app to go to
def into_main():
    u.SetWindowPos(t.HWND(main), None, 0, 0, 0, 0, 0x13); r = t.RECT(); u.GetWindowRect(t.HWND(main), ctypes.byref(r)); typist.click(r.left + 150, r.top + 12); time.sleep(.3)
    if u.GetForegroundWindow() != main: sys.exit(f"their window isn't in front, so this shows nothing: {typist.title()!r}, and under the click {typist.under(r.left + 150, r.top + 12)}")
try:
    for n in range(ROUNDS):
        for who, letters in {"nobody": "", "letters": "abcdefg", "spaces": " "}.items():
            for when in ("before the dialog", "once it is open"):
                into_main(); c.look(app.id); before = len(app.rows()); person = letters and when[0] == "b" and Person(letters); time.sleep(.3)
                outs = [c.act(app.id, ("click", "Rename…"))[1]]; time.sleep(.3); person = person or letters and Person(letters); time.sleep(.2)
                at = [typist.title()]; outs.append(c.act(app.id, ("type", "New name", f"Uwe{n}"))[1]); at.append(typist.title()); outs.append(c.act(app.id, ("click", "Use this name"))[1]); at.append(typist.title()); time.sleep(.3)
                if person: person.stop()
                after = c.look(app.id)[1]; rows = [(r["what"], r["control"], r["value"]) for r in app.rows()[before:]]; named = [v for w, _, v in rows if w == "renamed"]
                all_of = "\n".join(outs) + after.split("<window")[0]; told = "A key of the person's" in all_of; ok = "confirmed: type" in outs[1] and "NOT CONFIRMED: type" not in outs[1]
                kind = "nothing" if not named else "Uwe" if named == [f"Uwe{n}"] else "WITH THEIR KEYS"
                seen[who, when, kind, "told of a key" if told else "NOT TOLD", "refused" if "FAILED" in outs[1] + outs[2] else "done", "text confirmed" if ok else "text not confirmed"] += 1
                print(f"--- {who}, {when}, {n}: in front {at}; renamed {named}; rows {rows[-14:]}\n" + "\n".join(o[:420] for o in outs) + "\nlook: " + after[:260], flush=True)
                if 'dialog "Rename"' in after or "New name" in after: switch_to(shell); c.act(app.id, ("click", "Cancel")); time.sleep(.3)
finally: app.close(); mcp.stop()
print(f"\n### {NAME}")
for k, v in sorted(seen.items()): print("| " + " | ".join(k) + f" | {v} |")
