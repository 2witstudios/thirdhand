#!/usr/bin/env bash
# Temporary: at which part of the comparison the witness's clicks are lost. Runs inside as-an-app.sh.
cd "$(dirname "$0")/.."; out=build/why; mkdir -p $out; w=$PWD/proof/witness/target/release/witness
# Who is in front, whenever that changes, and once whom macOS holds responsible for the witness.
watching() {
  told=; last=
  while :; do
    now=$(lsappinfo info -only name "$(lsappinfo front)" 2>/dev/null); [ "$now" = "$last" ] || { echo "$(date +%T) in front: $now"; last=$now; }
    pid=$(pgrep -f "release/witness --seed" | head -1)
    if [ -z "$told" ] && [ -n "$pid" ]; then told=$(sudo launchctl procinfo "$pid" 2>/dev/null | grep -i responsible | tr '\n' ' '); echo "responsible for the witness: ${told:-not told}"; told=${told:-x}; fi
    sleep .1
  done
}
try() {
  name=$1; shift; from=$(date '+%Y-%m-%d %H:%M:%S')
  watching > $out/$name.front & watcher=$!
  "$@" > $out/$name.txt 2>&1
  kill $watcher 2>/dev/null; wait $watcher 2>/dev/null
  if grep -q '^ready' $out/$name.txt; then echo "$name: it began"; else echo "$name: FAILED: $(grep -m1 witness: $out/$name.txt | cut -c1-900)"; screencapture -x $out/$name.png; fi
  grep -m1 responsible $out/$name.front; grep -v responsible $out/$name.front | uniq | head -12 | tr '\n' ';'; echo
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
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value from access where service in ('kTCCServiceAccessibility','kTCCServicePostEvent') and (client like '%bash' or client like '%ython%' or client like '%witness' or client like '%Runner%')"
try 1-bash bash -c "true | $w --seed 1 | cut -c1-300"
try 2-python python3 $out/part.py alone
try 3-app python3 $out/part.py app
try 4-agent python3 $out/part.py agent
try 5-both python3 $out/part.py agent+app
try 6-in-run.sh proof/run.sh why 60 python3 $out/part.py agent+app
exit 0
