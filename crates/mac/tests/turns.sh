#!/bin/bash
# A trial: puts the row for a menu item into the older version beside this one. `turns.sh put <folder>`, then `turns.sh run <folder>`.
set -euo pipefail
new=$(cd "$(dirname "$0")/../../.." && pwd) old=$2
if [ "$1" = put ]; then
  for f in item.rs allow.sh mac/item.rs mac/photos.rs mac/timed.rs; do cp "$new/crates/mac/tests/$f" "$old/crates/mac/tests/$f"; done
  # These two came after 0.3.0.
  python3 - "$old" <<'P'
import re, sys
at = sys.argv[1] + "/crates/mac/tests/mac/timed.rs"
s = open(at).read()
for name in ("clipboard", "awaits"):
    s, n = re.subn(r"    fn " + name + r"\(.*?\n    }\n", "", s, flags=re.S); assert n == 1
s = s.replace(" Clipboard,", "").replace(" Place,", ""); open(at, "w").write(s)
P
  for t in "$new" "$old"; do
    python3 - "$t/crates/mac/Cargo.toml" <<'P'
import sys
s = open(sys.argv[1]).read(); mark = '[[test]]\nname = "web"'
assert s.count(mark) == 1
if 'name = "item"' not in s:
    open(sys.argv[1], "w").write(s.replace(mark, '[[test]]\nname = "item"\nharness = false\n\n' + mark))
P
  done
else
  for turn in "old new" "new old" "old new"; do
    for which in $turn; do
      echo "===== $which"
      "${!which}/crates/mac/tests/hosted.sh" item || echo "FAILED: $which"
    done
  done
fi
