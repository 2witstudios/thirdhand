"""test.py again and again, as long as there is time. What came in front is said each time, with what was done just then."""
import subprocess, sys, time
began, runs, came, longest = time.time(), 0, 0, 0
while time.time() - began + longest < 400:
    t = time.time(); r = subprocess.run([sys.executable, "app/windows/suite/test.py"], capture_output=True, text=True, encoding="utf8", errors="replace"); longest = max(longest, time.time() - t); runs += 1
    bad = [l for l in r.stdout.splitlines() if l.startswith("FAIL")]; came += any("came in front" in l for l in bad); L = r.stdout.splitlines()
    print(f"RUN {runs}: {time.time() - t:.0f} s, exit {r.returncode}, {len(bad)} red", *[f"\n   {l}\n   {L[i + 1][:900]}" for i, l in enumerate(L) if l.startswith("FAIL")], r.stderr[-400:], flush=True)
print(f"COUNT an app came in front in {came} of {runs} runs", flush=True); sys.exit(bool(came))
