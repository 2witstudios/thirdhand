#!/usr/bin/env bash
# Builds the Mac's test apps into build/proof.
set -euo pipefail
cd "$(dirname "$0")/../../.."
one() {
  local app=build/proof/$1.app; mkdir -p "$app/Contents/MacOS"
  cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.purepoint.proof.$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
<key>NSContactsUsageDescription</key><string>A test: nobody needs to answer.</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
P
  swiftc -O -parse-as-library -swift-version 5 proof/apps/mac/Log.swift "proof/apps/mac/$2" -o "$app/Contents/MacOS/$1"
  codesign --force --sign - "$app"
}
one ProofAppKit appkit.swift & a=$!
one ProofSwiftUI swiftui.swift & b=$!
one ProofQuestion question.swift & c=$!
wait $a; wait $b; wait $c
