#!/bin/sh
# Everything CI checks on the engine, in the same words. `./check.sh rules` runs one part.
set -eu
cd "$(dirname "$0")"

fmt() { cargo fmt --all --check; }
lint() { cargo clippy --workspace --all-targets --locked --quiet -- -D warnings; }
rules() { cargo run --quiet --locked -p rules; }
tests() { cargo test --workspace --locked --quiet; }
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
for part in ${*:-fmt lint rules tests supply secrets}; do
  echo "== $part"
  "$part" || failed="$failed $part"
done
[ -z "$failed" ] || { echo "FAILED:$failed" >&2; exit 1; }
