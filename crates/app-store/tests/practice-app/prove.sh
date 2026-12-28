#!/bin/sh
# On a Mac with Xcode, without an account: archives the practice app for iPhone and Mac, checks both archives,
# then asks for a build signed for the store. That has to fail, in the archive or the export, for a reason the tool
# names. Uploads nothing.
set -eu
cd "$(dirname "$0")"
bin=${1:?the app-store program}
# With a few variables of its own, and none of whoever runs this.
tool() { env -i HOME="$HOME" TMPDIR="${TMPDIR:-/tmp}" PATH=/usr/bin:/bin:/usr/sbin:/sbin "$bin" "$@"; }

one() {
  brief=$1 made=made/$2 version=$3 build=$4
  tool build "$brief.toml" || return 1
  about() { plutil -extract "ApplicationProperties.$1" raw -o - "$made/app.xcarchive/Info.plist"; }
  [ "$(about CFBundleShortVersionString) $(about CFBundleVersion)" = "$version $build" ] || return 1
  [ "$(about CFBundleIdentifier)" = com.example.practice ] || return 1
  # Apple takes no app for iPhone without an icon, and asks about encryption where the app doesn't say.
  if [ "$brief" = phone ]; then
    in=$made/app.xcarchive/Products/Applications/Notes.app
    [ -f "$in/Assets.car" ] && plutil -extract CFBundleIcons json -o - "$in/Info.plist" | grep -q AppIcon || return 1
    [ "$(plutil -extract ITSAppUsesNonExemptEncryption raw -o - "$in/Info.plist")" = false ] || return 1
  fi
  # Signed for the store, it can't get further here. The reason has to have a name.
  sed 's/signing = "none"/signing = "local"/' "$brief.toml" > "$brief-store.toml"
  if tool build "$brief-store.toml" > "$brief.said" 2>&1; then echo "$brief: exported without an account?"; return 1; fi
  cat "$brief.said"
  grep -q '^problem ' "$brief.said"
}

failed=0
# One after the other: Xcode builds a project in one folder, and two builds there lock each other out.
one phone IOS-1.10-7 1.10 7 || failed=1
one mac MAC_OS-2.0.1-12 2.0.1 12 || failed=1
[ $failed = 0 ] || { grep -h "error:" made/*/*.log | sort -u | head -40; exit 1; }
echo "Both were archived with the brief's numbers, and what stops a signed build has a name."
