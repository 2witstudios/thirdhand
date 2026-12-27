#!/bin/bash
# Only on a hosted machine: it sets the account's password, and types.
[ "$RUNNER_ENVIRONMENT" = github-hosted ] || exit 1
right=right-$RANDOM; sudo dscl . -passwd /Users/runner "$right"; echo "password set: $?"
for way in nothing return wrong ax right; do
  ./owner > log & pid=$!
  for _ in $(seq 60); do grep -q ready log && break; sleep 0.1; done
  screencapture -x "$way.png"
  dialog=$(grep -m1 "^window" log | sed -E 's/.* pid ([0-9]+) .*/\1/')
  case $way in
    return) ./post return 0 ;;
    wrong) ./post type 0 wrong-one ;;
    right) ./post type 0 "$right" ;;
    ax) [ -n "$dialog" ] && ./post ax "$dialog" > said; cat said ;;
  esac
  for _ in $(seq 40); do grep -qE "said|nothing in" log && break; sleep 0.1; done
  kill $pid 2>/dev/null; wait $pid 2>/dev/null; echo "-- $way"; cat log
done
