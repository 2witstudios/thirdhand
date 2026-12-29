"""The whole of test.py with two builds in turns, as long as there is time."""
import collections, os, pathlib, subprocess, sys, time
HERE = pathlib.Path(__file__).resolve().parent; began, longest, n = time.time(), 0, 0; score = collections.defaultdict(collections.Counter)
while time.time() - began + 2 * longest < int(sys.argv[1]):
    for build in (("build", "build-before") if n % 2 == 0 else ("build-before", "build")):
        t = time.time(); r = subprocess.run([sys.executable, str(HERE / "seen_front.py")], capture_output=True, text=True, encoding="utf8", errors="replace", env={**os.environ, "BUILT": str(HERE / build)}); longest = max(longest, time.time() - t)
        L = r.stdout.splitlines(); bad = [i for i, l in enumerate(L) if l.startswith("FAIL")]; row = any("came in front" in L[i] for i in bad); calls = [l.split(":")[0] for l in L if l.startswith("CALL ")]
        score[build]["runs"] += 1; score[build]["the row is red"] += row; score[build].update(calls)
        print(f"RUN {n} {build}: {time.time() - t:.0f} s, exit {r.returncode}, {len(bad)} red; {calls}", *[f"\n   {L[i]}\n   {L[i + 1][:700]}" for i in bad], r.stderr[-300:], flush=True)
        if row or n < 2 or not calls: print("\n".join("   " + l[:2500] for i, l in enumerate(L) if l.startswith(("CALL ", "  LOOKED", "  TOLD", "  TRACE"))), flush=True)
    n += 1
print("TOTAL " + "; ".join(f"{b} {dict(s)}" for b, s in score.items()), flush=True)
