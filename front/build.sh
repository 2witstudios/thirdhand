#!/usr/bin/env bash
# The host as a plain program, and three apps with names of their own.
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p out
swiftc -O -swift-version 5 front.swift -o out/host
for n in One Two Launcher; do
  mkdir -p "out/$n.app/Contents/MacOS"; cp out/host "out/$n.app/Contents/MacOS/$n"
  cat > "out/$n.app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.purepoint.thirdhand.front.$n</string><key>CFBundleName</key><string>$n</string>
<key>CFBundleExecutable</key><string>$n</string><key>CFBundlePackageType</key><string>APPL</string><key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
P
  codesign --force --sign - "out/$n.app"
done
