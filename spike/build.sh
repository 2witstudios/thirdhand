#!/usr/bin/env bash
# Build both readers, optimised, the call counter, and the app that changes itself. build.sh has made the test apps.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build
sources=(); for f in Sources/*.swift; do [ "$f" = Sources/main.swift ] || sources+=("$f"); done
swiftc -O -swift-version 5 "${sources[@]}" spike/swift/main.swift -o build/spike-swift & a=$!
swiftc -O -swift-version 5 spike/apps/changes.swift -o build/changes & b=$!
clang -O2 -dynamiclib -framework ApplicationServices spike/count/count.c -o build/count.dylib & c=$!
wait $a; wait $b; wait $c
cd spike/rust
cargo build --release --locked --target-dir target && cp target/release/spike-rust ../../build/spike-rust
cargo build --release --locked --features raw --target-dir target && cp target/release/spike-rust ../../build/spike-rust-raw
