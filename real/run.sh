#!/bin/bash
# Only on a hosted machine: it clicks and types.
[ "$RUNNER_ENVIRONMENT" = github-hosted ] || exit 1
sw_vers -productVersion; csrutil status
for p in prohibited accessory; do
  echo "== $p"
  for w in hid session annotated nosource private forged-hid forged-session forged-annotated topid forged-topid old iohid ax device rootdevice rootiohid script; do
    : > log; ./panel log $p & pid=$!
    for _ in $(seq 50); do grep -q ready log && break; sleep 0.1; done
    [ $w = hid ] && grep key: log; [ $w = hid ] && head -1 log
    : > said
    case $w in
      root*) sudo ./post ${w#root} $pid > said 2>&1 ;;
      script) osascript -e 'tell application "System Events" to key code 36' > said 2>&1 & s=$!; sleep 4; kill $s 2>/dev/null ;;
      *) ./post $w $pid > said 2>&1 ;;
    esac
    sleep 0.5; kill $pid; wait $pid 2>/dev/null
    echo "-- $w"; cat said; tail -n +3 log
  done
done
exit 0
