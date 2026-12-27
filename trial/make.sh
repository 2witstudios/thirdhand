#!/bin/sh
# make.sh <where.app> <identifier> <version> <identity> [certificate hash]: the trial's app, signed inside out.
set -eu
at=$1 id=$2 version=$3 who=$4 leaf=${5:-}
c=$at/Contents; rm -rf "$at"; mkdir -p "$c/MacOS" "$c/Library/LaunchAgents"
w=$(mktemp -d)
printf 'enum Built { static let id = "%s"; static let version = "%s" }\n' "$id" "$version" > "$w/built.swift"
here=$(dirname "$0")
cp "$here/probe.swift" "$w/main.swift"
swiftc -swift-version 5 -suppress-warnings -target "$(uname -m)-apple-macosx15.0" "$w/main.swift" "$w/built.swift" -o "$c/MacOS/thirdhand"
cp "$c/MacOS/thirdhand" "$c/MacOS/app-store"
n=$c/Helpers/app-store.app/Contents; mkdir -p "$n/MacOS"
cp "$c/MacOS/thirdhand" "$c/Helpers/app-store"; cp "$c/MacOS/thirdhand" "$n/MacOS/app-store"
cat > "$n/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id.app-store</string><key>CFBundleExecutable</key><string>app-store</string>
<key>CFBundleName</key><string>app-store</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string><key>CFBundleVersion</key><string>$version</string>
<key>LSUIElement</key><true/></dict></plist>
P
cat > "$c/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string><key>CFBundleExecutable</key><string>thirdhand</string>
<key>CFBundleName</key><string>thirdhand</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string><key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>15.0</string><key>LSUIElement</key><true/></dict></plist>
P
cat > "$c/Library/LaunchAgents/$id.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>Label</key><string>$id</string><key>BundleProgram</key><string>Contents/MacOS/thirdhand</string>
<key>ProgramArguments</key><array><string>thirdhand</string><string>serve</string></array>
<key>MachServices</key><dict><key>$id.introduce</key><true/></dict>
<key>LimitLoadToSessionType</key><string>Aqua</string><key>ExitTimeOut</key><integer>10</integer>
<key>ProcessType</key><string>Interactive</string></dict></plist>
P
sign() { # <path> <identifier>
  if [ -n "$leaf" ]; then
    codesign -f -s "$who" -o runtime --timestamp=none -i "$2" -r "=designated => identifier \"$2\" and certificate leaf = H\"$leaf\"" "$1"
  else codesign -f -s "$who" -o runtime -i "$2" "$1"; fi
}
sign "$c/MacOS/app-store" "$id.app-store"
sign "$c/Helpers/app-store" "$id.app-store"; sign "$c/Helpers/app-store.app" "$id.app-store"
sign "$at" "$id"
codesign --verify --deep --strict "$at"
rm -rf "$w"
