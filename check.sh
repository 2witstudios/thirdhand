#!/bin/sh
# Everything CI checks on the engine, in the same words. `./check.sh rules` runs one part.
set -eu
cd "$(dirname "$0")"

fmt() { cargo fmt --all --check; }
lint() { cargo clippy --workspace --all-targets --locked --quiet -- -D warnings; }
# What only Windows compiles, looked at from here. It needs no Windows and no linker, but the target:
# rustup target add x86_64-pc-windows-msvc
windows() {
  on=x86_64-pc-windows-msvc
  if ! rustup target list --installed 2> /dev/null | grep -q "^$on\$"; then echo "left out: $on isn't installed"; return; fi
  cargo clippy --target $on -p windows-hands -p thirdhand-windows --all-targets --locked --quiet -- -D warnings
}
rules() { cargo run --quiet --locked -p rules; }
# Whether each fault that is planted still quotes one place, and only one: in the engine, and in the hands for the Mac.
faults() { ./faults.sh --there && crates/mac/tests/faults.sh --there; }
tests() { run --workspace; }
# The same in two parts, which CI does on two machines.
tests_engine() { run -p engine; }
tests_rest() { run --workspace --exclude engine; }
# For breaks.sh, which needs no more than that a test fails, or never ends.
tests_lib() { run -p engine --lib; }
# The test programs side by side, each in its package's folder and told where that is, as cargo would. One that fails shows
# all it said, and `limit.sh` ends one that goes on without end. How long each test took is only told with the variable that
# opens what isn't settled in Rust; nothing is compiled with it.
run() (
  export here=$PWD said=$(mktemp -d); trap 'rm -rf "$said"' EXIT
  cargo test "$@" --locked --quiet --no-run --message-format=json > "$said/all.json" || {
    cargo test "$@" --locked --quiet --no-run; exit 1; }
  sed -n '/"profile":{[^}]*"test":true}/s/.*"manifest_path":"\([^"]*\)\/Cargo.toml".*"executable":"\([^"]*\)".*/\1|\2/p' \
    "$said/all.json" > "$said/programs"
  [ -s "$said/programs" ] || { echo "no tests" >&2; exit 1; }
  # By the number of its line: macOS lets xargs put no more than 255 bytes into one, and two paths can be longer.
  seq "$(wc -l < "$said/programs")" | xargs -P 4 -n 1 sh -c 'line=$(sed -n "$1p" "$said/programs"); cd "${line%|*}" || exit 1
    p=${line#*|}; log=$said/${p##*/}.log
    if RUSTC_BOOTSTRAP=1 CARGO_MANIFEST_DIR=$PWD LONGEST=300 "$here/limit.sh" "$p" -Z unstable-options --report-time > "$log" 2>&1; then grep -E "^(test result: ok|not run: )" "$log"; else
      cat "$log"
      # Which test it was at, for one that was ended.
      ! grep -q "FAILED: ended after" "$log" || "$p" --list | sed -n "s/: test\$//p" | while read -r t; do
        grep -q "^test $t .*ok" "$log" || echo "without an end: $t"; done
      exit 1; fi' - || exit 1
  # Each has to have said that it is done, or that it didn't run and why.
  [ "$(grep -lE "^(test result: ok|not run: )" "$said"/*.log | wc -l)" -eq "$(wc -l < "$said/programs")" ] || exit 1
  echo "== the ten slowest tests"
  sed -n 's/^test \(.*\) \.\.\. ok <\([0-9.]*\)s>$/\2 s  \1/p' "$said"/*.log | sort -rn | head
  cargo test "$@" --locked --quiet --doc || exit 1
  # Last, so that nobody misses it. Where they do run, on a hosted Mac, `crates/mac/tests/hosted.sh` fails if one says this.
  left=$(grep -l "^not run: " "$said"/*.log | sed 's/.*\///; s/-[0-9a-f]*\.log$//' | sort | tr '\n' ' ')
  [ -z "$left" ] || echo "== not run here, $(echo "$left" | wc -w | tr -d ' '): $left"
)
supply() { cargo deny --log-level error --workspace check; }
# Of what git tracks or would: nothing can hide in a folder called `build`.
secrets() (
  copy=$(mktemp -d); trap 'rm -rf "$copy"' EXIT
  git -c core.quotepath=off ls-files --cached --others --exclude-standard --deduplicate |
    while IFS= read -r f; do [ ! -f "$f" ] || printf '%s\n' "$f"; done | tar -cf - -T - | tar -xf - -C "$copy"
  gitleaks dir "$copy" --no-banner --redact --log-level warn
)

# Every part runs, so one failure doesn't hide another.
failed=
for part in ${*:-fmt lint windows rules faults tests supply secrets}; do
  echo "== $part"
  "$part" || failed="$failed $part"
done
[ -z "$failed" ] || { echo "FAILED:$failed" >&2; exit 1; }
