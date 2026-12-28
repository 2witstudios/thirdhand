#!/bin/bash
# For a trial only: whether macOS's helper for Accessibility runs by now, since when, and who asked.
echo "ASKS after $1"
ps -axo pid,ppid,lstart,command | grep -i "[u]niversalAccessAuthWarn" | sed "s/^/ASKS $1: /" || true
sudo log show --last 4m --info --debug --style compact --predicate 'process == "tccd" AND eventMessage CONTAINS "kTCCServiceAccessibility"' \
  | grep -iE "AUTHREQ_ATTRIBUTION|AUTHREQ_PROMPTING|prompt" | sort -u -k 6 | tail -12 | cut -c1-420 | sed "s/^/ASKS $1: /" || true
