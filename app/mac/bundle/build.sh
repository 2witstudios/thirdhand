#!/bin/sh
# build.sh <folder> [--test] [--here]: thirdhand.app, not signed yet. `sign.sh` does that, in a job without this one's code.
#   --test   the copy that is tried out beside the stable one: thirdhand-test.app, with an identifier of its own
#   --here   for this Mac's processor alone, which is quicker
set -eu
cd "$(dirname "$0")/../../.."
to=$1; shift
id=dev.purepoint.thirdhand name=thirdhand targets="aarch64-apple-darwin x86_64-apple-darwin"
for option; do
  case $option in
    --test) id=$id.test name=thirdhand-test ;;
    --here) targets=$(rustc -vV | sed -n 's/^host: //p') ;;
    *) echo "no such option: $option" >&2; exit 2 ;;
  esac
done
version=$(cargo metadata --no-deps --locked --format-version 1 | sed 's/.*"name":"thirdhand-mac","version":"\([^"]*\)".*/\1/')
app=$to/$name.app
# An app of its own. In thirdhand's folder of programs macOS would take it for thirdhand, and give it its permission.
store=$app/Contents/Helpers/app-store.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Library/LaunchAgents" "$store/Contents/MacOS"

export MACOSX_DEPLOYMENT_TARGET=15.0
set --; for target in $targets; do set -- "$@" --target "$target"; done
cargo build --release --locked -p thirdhand-mac "$@"
for program in "thirdhand-app-store $store/Contents/MacOS/app-store" "thirdhand $app/Contents/MacOS/thirdhand"; do
  set --; for target in $targets; do set -- "$@" "target/$target/release/${program%% *}"; done
  lipo -create "$@" -output "${program#* }"
done

for file in Info.plist:Info.plist agent.plist:Library/LaunchAgents/$id.plist \
  app-store.plist:Helpers/app-store.app/Contents/Info.plist; do
  sed "s/%ID%/$id/g; s/%NAME%/$name/g; s/%VERSION%/$version/g" "app/mac/bundle/${file%%:*}" > "$app/Contents/${file#*:}"
  plutil -lint -s "$app/Contents/${file#*:}"
done
cp LICENSE "$app/Contents/Resources/"
echo "$app"
