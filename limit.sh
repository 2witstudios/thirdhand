#!/bin/sh
# Runs a test program, and ends it after five minutes, or once it holds 2 GB together with what it has started. One without
# an end once took 63 GB, on a computer that somebody was using. Cargo starts every test by this (`.cargo/config.toml`), and
# so does `check.sh`. LONGEST=600 gives it ten minutes.
#   ./limit.sh program arguments
# What `cargo run` starts is no test, and lies elsewhere. GitHub's machines are nobody's, and their jobs have limits of
# their own: there only `check.sh` sets one.
case $1 in */deps/*) ;; *) exec "$@" ;; esac
[ -n "${LONGEST:-}" ] || [ -z "${CI:-}" ] || exec "$@"
# In a group of its own, which is counted and ended as one.
perl -e 'setpgrp; exec @ARGV' "$@" & program=$!
# This one keeps nothing open that somebody could wait for the end of.
(
  seconds=0
  while sleep 1 && kill -0 $program; do
    seconds=$((seconds + 1)) held=$(ps -axo pgid=,rss= | awk -v g=$program '$1 == g { n += $2 } END { print n + 0 }')
    if [ $seconds -ge "${LONGEST:-300}" ] || [ "$held" -gt 2000000 ]; then kill -9 -- -$program; fi
  done
) > /dev/null 2>&1 &
watch=$!
trap 'kill -- -$program $watch 2> /dev/null; exit 130' HUP INT TERM
ended=0; wait $program || ended=$?
kill $watch 2> /dev/null || :
[ $ended != 137 ] || echo "$1 --- FAILED: ended after ${LONGEST:-300} s, or because it held 2 GB" >&2
exit $ended
