#!/bin/bash
# A trial: puts the row for a menu item into the older versions beside this one, and the probe into all. `turns.sh put`, then `turns.sh run`,
# in the folder that has all three: new, main and old.
set -euo pipefail
at=$PWD
if [ "$1" = put ]; then
  for t in main old; do
    for f in item.rs allow.sh mac/item.rs mac/photos.rs mac/timed.rs; do cp "new/crates/mac/tests/$f" "$t/crates/mac/tests/$f"; done
  done
  for t in new main old; do
    python3 new/crates/mac/tests/probe.py "$t"
    python3 - "$t" <<'P'
import re, sys
at = sys.argv[1]
# What the older ones don't have.
has = open(at + "/crates/engine/src/hands.rs").read()
file = at + "/crates/mac/tests/mac/timed.rs"
s = open(file).read()
for name, word in (("clipboard", " Clipboard,"), ("awaits", " Place,")):
    if f"fn {name}(" not in has:
        s, n = re.subn(r"    fn " + name + r"\(.*?\n    }\n", "", s, flags=re.S)
        assert n == 1
        s = s.replace(word, "")
open(file, "w").write(s)
file = at + "/crates/mac/Cargo.toml"
s, mark = open(file).read(), '[[test]]\nname = "web"'
assert s.count(mark) == 1
open(file, "w").write(s.replace(mark, '[[test]]\nname = "item"\nharness = false\n\n' + mark))
P
  done
else
  # Blocks of five tries on each page, 40 of each in all. Who goes first is swapped from block to block.
  block=0
  while read -r a b c; do
    block=$((block + 1))
    for which in $a $b $c; do
      echo "===== $which, block $block"
      THIRDHAND_BLOCK=$block "$at/$which/crates/mac/tests/hosted.sh" item </dev/null || { echo "FAILED: $which"; exit 1; }
    done
  done <<'B'
old new main
new old main
main old new
new main old
old main new
main new old
old new main
new old main
B
fi
