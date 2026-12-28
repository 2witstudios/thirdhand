#!/usr/bin/env bash
# Temporary: at which part of the comparison the witness's clicks are lost. Runs inside as-an-app.sh.
cd "$(dirname "$0")/.."; out=build/why; mkdir -p $out; w=$PWD/proof/witness/target/release/witness
try() {
  name=$1; shift; from=$(date '+%Y-%m-%d %H:%M:%S'); "$@" > $out/$name.txt 2>&1
  if grep -q '^ready' $out/$name.txt; then echo "$name: it began"; else echo "$name: FAILED: $(grep -m1 witness: $out/$name.txt | cut -c1-900)"; screencapture -x $out/$name.png; fi
  sudo log show --start "$from" --style compact --info --debug --predicate 'subsystem == "com.apple.TCC" AND (eventMessage CONTAINS "PostEvent" OR eventMessage CONTAINS "Accessibility")' 2>/dev/null | cut -c1-600 > $out/$name.tcc
  grep -i 'witness' $out/$name.tcc | grep -i 'PostEvent' | tail -3 | cut -c1-500
}
cat > $out/part.py <<P
import subprocess, sys, time
sys.path[:0] = ["proof/rivals", "proof/apps", "proof/witness", "bench"]
what, app, t = sys.argv[1], None, None
if what != "alone":
    from routes import Thirdhand
    from check import App
    if "agent" in what: t = Thirdhand()
    if "app" in what: app = App("appkit", witnessed=True)
r = subprocess.run(["$w", "--seed", "1"], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True); print(r.stdout[:300], flush=True)
if app: print([x for x in app.rows() if x["what"] == "mouse"]); app.close()
if t: t.close()
P
try 1-bash bash -c "true | $w --seed 1 | cut -c1-300"
try 2-python python3 $out/part.py alone
try 3-app python3 $out/part.py app
try 4-agent python3 $out/part.py agent
try 5-both python3 $out/part.py agent+app
try 6-in-run.sh proof/run.sh why 60 python3 $out/part.py agent+app
exit 0
