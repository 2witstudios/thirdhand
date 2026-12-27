#!/bin/sh
# Everything CI checks on the engine, in the same words. `./check.sh rules` runs one part.
set -eu
cd "$(dirname "$0")"

fmt() { cargo fmt --all --check; }
lint() { cargo clippy --workspace --all-targets --locked --quiet -- -D warnings; }
rules() { cargo run --quiet --locked -p rules; }
tests() { cargo test --workspace --locked --quiet; }
supply() { cargo deny --log-level error --workspace check; }
secrets() { gitleaks dir . --no-banner --redact --log-level warn; }

for part in ${*:-fmt lint rules tests supply secrets}; do
  echo "== $part"
  "$part" || { echo "FAILED: $part" >&2; exit 1; }
done
