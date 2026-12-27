#!/usr/bin/env bash
# Build and sign build/thirdhand.app, and the test fixture. macOS ties the Accessibility permission to
# the bundle ID and signer, so rebuilding keeps it and changing either asks again.
set -euo pipefail
cd "$(dirname "$0")"
sign="${SIGN_IDENTITY:-Developer ID Application}"
app=build/thirdhand.app
mkdir -p "$app/Contents/MacOS" build/HandFixture.app/Contents/MacOS
plist() { cat > "$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleName</key><string>$3</string>
<key>CFBundleExecutable</key><string>$3</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
}
plist "$app" "${BUNDLE_ID:-dev.purepoint.thirdhand}" thirdhand
plist build/HandFixture.app dev.purepoint.handfixture HandFixture
swiftc -O -swift-version 5 Sources/*.swift -o "$app/Contents/MacOS/thirdhand" &
swiftc -O -swift-version 5 bench/fixture/main.swift -o build/HandFixture.app/Contents/MacOS/HandFixture &
swiftc -O -swift-version 5 bench/hard/main.swift -o build/hard &
swiftc -O -swift-version 5 bench/witness/main.swift -o build/witness &
wait %1; wait %2; wait %3; wait %4
for n in HandOrders HandEntry HandSettings; do
  mkdir -p build/$n.app/Contents/MacOS; plist build/$n.app dev.purepoint.$n $n
  cp build/hard build/$n.app/Contents/MacOS/$n; codesign --force --sign - build/$n.app
done
codesign --force --options runtime --sign "$sign" "$app"
codesign --force --sign - build/HandFixture.app
codesign --verify --strict "$app"
echo "built $app"
