#!/bin/bash
# one.sh <seen> <label> <what>: what one session sees, with the job loaded or removed. It changes nothing but the stand-in's own process.
seen=$1 label=$2 what=$3 job=gui/$(id -u)/$2 name=$2.introduce
runs() { launchctl print "$job" 2>/dev/null | sed -n 's/^[[:space:]]*pid = //p' | head -1; }
echo "RESULT $what | parent $PPID, started as $(id -un | wc -c | tr -d ' ') letters, SSH_CONNECTION ${SSH_CONNECTION:+set}, running before: $(runs)"
said=$(launchctl kickstart "$job" 2>&1); code=$?
sleep 1
echo "RESULT $what | kickstart: exit $code ${said:-says nothing}; the stand-in runs: $([ -n "$(runs)" ] && echo yes || echo no)"
"$seen" look "$name" "$what, after kickstart"
if [ -n "$(runs)" ]; then
  kill -KILL "$(runs)"; sleep 2
  echo "RESULT $what | ended: runs $([ -n "$(runs)" ] && echo yes || echo no)"
  "$seen" look "$name" "$what, loaded and not running"
fi
echo "done $what"
