"""The Proof lane's checks on its test apps in Windows' other toolkits. `PROOF` is a checkout of theirs with the apps built.
usage: toolkits.py winforms|wpf|winui|win32"""
import os, pathlib, subprocess, sys, time
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
import check
EXES = {"win32": "proof-win32.exe", "winforms": "winforms/ProofWinForms.exe", "wpf": "wpf/ProofWpf.exe", "winui": "winui/ProofWinUI.exe"}
class App(check.App):
    """Theirs, started and ended the way it is done here."""
    def __init__(self, name):
        self.name, self.log, self.server = name, here.OUT / f"proof-{name}.jsonl", None; self.log.unlink(missing_ok=True); self.launched = time.time()
        self.process = subprocess.Popen([PROOF / "build/proof" / EXES[name], name, self.log]); self.id = str(self.process.pid)
        self.opened = self.told("ready", seconds=20)
    def close(self): self.process.kill(); self.process.wait()
bad = 0
for name in sys.argv[1:]:
    c = mcp.start(); app = App(name); print(f"- {name}", flush=True)
    try:
        for what, passed, seen in check.checks(app, c):
            print(("ok   " if passed else "FAIL ") + what + ("" if passed else f"\n     saw: {str(seen)[:1500]}"), flush=True)
            if not passed: bad += 1; here.keep(f"{name}-{what}")
    finally: app.close()
mcp.stop(); mcp.not_confirmed(); print(f"{bad} failed"); sys.exit(bool(bad))
