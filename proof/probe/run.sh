#!/usr/bin/env bash
# Builds a probe as an app and starts it from behind, as thirdhand is: what a program may do with the front depends on that.
set -euo pipefail
app=$PWD/build/$1.app out=$PWD/build/$1.txt
if [ "${2:-}" = build ]; then
  mkdir -p "$app/Contents/MacOS"
  printf '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>dev.purepoint.probe.%s</string><key>CFBundleExecutable</key><string>%s</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>' "$1" "$1" > "$app/Contents/Info.plist"
  swiftc -O -swift-version 5 "proof/probe/$1.swift" -o "$app/Contents/MacOS/$1"; codesign --force --sign - "$app"; exit
fi
open -g -n "$app" --args "$out"; sleep 1
for _ in $(seq 100); do pgrep -x "$1" > /dev/null || break; sleep 1; done
cat "$out"
