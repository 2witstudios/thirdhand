#!/bin/sh
# Runs a test program, and ends it after five minutes, or once it holds 2 GB together with what it has started. One without
# an end once took 63 GB, on a computer that somebody was using. Cargo starts every test by this (`.cargo/config.toml`), and
# so does `check.sh`. LONGEST=600 gives it ten minutes.
#   ./limit.sh program arguments
# What `cargo run` starts is no test, and lies elsewhere. GitHub's machines are nobody's, and their jobs have limits of
# their own: there only `check.sh` sets one.
case $1 in */deps/*) ;; *) exec "$@" ;; esac
[ -n "${LONGEST:-}" ] || [ -z "${CI:-}" ] || exec "$@"
# In a session and a group of its own, which is counted and ended as one. Of -g one system reads the first, the other the second.
perl -MPOSIX=setsid -e 'setsid; exec @ARGV' "$@" & program=$!
# Ten times a second, as a loop can take several GB in one. This one keeps nothing open that somebody could wait for the end of.
# `kill -9 -- -$program` would end nothing in dash, which is `sh` on Ubuntu.
(
  end=$(($(date +%s) + ${LONGEST:-300})) looks=0
  while sleep 0.1 && kill -0 $program; do
    held=0; for one in $(ps -o rss= -g $program); do held=$((held + one)); done
    looks=$((looks + 1)) over=0; [ $((looks % 10)) -ne 0 ] || [ "$(date +%s)" -lt $end ] || over=1
    if [ $over = 1 ] || [ $held -gt 2000000 ]; then kill -9 -$program || kill -9 $program; fi
  done
) > /dev/null 2>&1 &
watch=$!
trap 'kill -- -$program $watch 2> /dev/null; exit 130' HUP INT TERM
ended=0; wait $program || ended=$?
kill $watch 2> /dev/null || :
[ $ended != 137 ] || echo "$1 --- FAILED: ended after ${LONGEST:-300} s, or because it held 2 GB" >&2
[ $ended != 137 ] || ! kill -0 -$program 2> /dev/null || echo "What $1 started is still running, in group $program." >&2
exit $ended
