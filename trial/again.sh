#!/bin/bash
# What the first trial left open, and thirdhand.app itself with two versions signed by one certificate. Hosted Macs only.
set -u
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on GitHub's hosted machines"; exit 1; }
cd "$(dirname "$0")"; W=/tmp/again; mkdir -p $W; me=gui/$(id -u)
db="/Library/Application Support/com.apple.TCC/TCC.db"
t() { printf '%-50s %s\n' "$1" "${*:2}" | cut -c1-900; }
part() { printf '\n## %s\n' "$1"; }
. ./lib.sh
sw_vers -productVersion; uname -m
security create-keychain -p trial $W/k.keychain-db; security unlock-keychain -p trial $W/k.keychain-db; security set-keychain-settings $W/k.keychain-db
one=$(cert again)
security set-key-partition-list -S apple-tool:,apple:,codesign: -k trial $W/k.keychain-db >/dev/null 2>&1
security list-keychains -d user -s $W/k.keychain-db login.keychain-db

part "Where app-store has to be"
id=dev.purepoint.trial2; A=/Applications/thirdhand-two.app; P=$A/Contents/MacOS/thirdhand
sh make.sh $A $id 1 $one $one 2>&1 | grep -v replacing
cp $A/Contents/MacOS/app-store $W/app-store
loose() { printf made-up | "$1" loose 3<&0; }
places() {
  t "beside thirdhand, loose" "$(loose $A/Contents/MacOS/app-store)"
  t "in Helpers, loose" "$(loose $A/Contents/Helpers/app-store)"
  t "in an app of its own, loose" "$(loose $A/Contents/Helpers/app-store.app/Contents/MacOS/app-store)"
  t "outside, loose" "$(loose $W/app-store)"
}
echo "- nobody but this shell has the permission"; places
t "register" "$($P register)"
t "thirdhand, before" "$($P ask facts)"
allow $id "$(dr $A)"
echo "- thirdhand has it"; places
t "an app of its own, started by thirdhand, loose" "$($P ask helper-loose)"

part "Whether a running one notices"
t "after 1 s" "$($P ask facts)"
$P post; sleep 3
t "told as macOS tells it, after 3 s more" "$($P ask facts)"
launchctl kill TERM $me/$id; sleep 4
t "started again" "$($P ask facts)"
sudo sqlite3 "$db" "DELETE FROM access WHERE client = '$id';"; sudo pkill -x tccd; sleep 1; $P post; sleep 3
t "taken away and told" "$($P ask facts)"
launchctl kill TERM $me/$id; sleep 4
t "started again" "$($P ask facts)"
$P unregister > /dev/null

part "thirdhand.app"
cd ..; id=dev.purepoint.thirdhand; A=/Applications/thirdhand.app; P=$A/Contents/MacOS/thirdhand
sealed() { # <app>: signed inside out with our certificate
  local s i; for s in "$1/Contents/Helpers/app-store.app" "$1"; do
    i=$(plutil -extract CFBundleIdentifier raw "$s/Contents/Info.plist")
    codesign -f -s $one -o runtime --timestamp=none -r "=designated => identifier \"$i\" and certificate leaf = H\"$one\"" "$s" 2>/dev/null
  done; codesign --verify --deep --strict "$1" || echo "not signed"
}
ms() { perl -MTime::HiRes=time -e 'printf "%d", time*1000'; }
build() { app/mac/bundle/build.sh $W/$1 --here > $W/build 2>&1 || tail -20 $W/build; sealed $W/$1/thirdhand.app; ditto -c -k --keepParent $W/$1/thirdhand.app $W/$1.zip; }
build 1
sed -i '' 's/^version = "0.2.0"/version = "0.2.1"/' Cargo.toml; cargo update -q --workspace --offline
build 2
# A third that says 0.2.2 and never answers.
mkdir $W/3; ditto $W/2/thirdhand.app $W/3/thirdhand.app
plutil -replace CFBundleShortVersionString -string 0.2.2 $W/3/thirdhand.app/Contents/Info.plist
plutil -replace ProgramArguments.1 -string nonsense $W/3/thirdhand.app/Contents/Library/LaunchAgents/$id.plist
sealed $W/3/thirdhand.app; ditto -c -k --keepParent $W/3/thirdhand.app $W/3.zip

here() { plutil -extract CFBundleShortVersionString raw $A/Contents/Info.plist; }
known() { launchctl print $me/$id > /dev/null 2>&1; }
fresh() { # version 1, installed and running
  [ ! -d $A ] || { $P quit; $P unregister; } > /dev/null 2>&1
  rm -rf $A ~/Library/Application\ Support/thirdhand; ditto $W/1/thirdhand.app $A; $P register; $P running > /dev/null
}
call() { printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"look","arguments":{}}}\n' $1; }
first='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"trial","version":"1"}}}'
look() { { echo "$first"; echo '{"jsonrpc":"2.0","method":"notifications/initialized"}'; call 2; sleep 6; } | $P mcp | grep '"id":2' | cut -c1-600; }

ditto $W/1/thirdhand.app $A
t "install" "$($P install 2>&1)"
t "running" "$($P running 2>&1)"
t "status" "$($P status 2>&1)"
t "look, without the permission" "$(look)"
allow $id "$(dr $A)"
t "look, given it while it runs" "$(look)"
$P quit; t "look, started again" "$(look)"
t "app-store" "$($A/Contents/Helpers/app-store.app/Contents/MacOS/app-store 2>&1 | head -1)"
t "stop" "$($P stop 2>&1)"; rm -f ~/.thirdhand/stopped; $P quit

part "An agent that stays connected through an update"
mkfifo $W/in; $P mcp < $W/in > $W/out 2> $W/err & exec 7> $W/in
echo "$first" >&7; echo '{"jsonrpc":"2.0","method":"notifications/initialized"}' >&7; call 2 >&7; sleep 4
from=$(ms); t "update" "$($P update $W/2.zip 2>&1)"; t "it took, ms" "$(( $(ms) - from ))"
t "running" "$($P running 2>&1), in the app $(here)"
call 3 >&7; sleep 6; exec 7>&-
t "what the agent heard" "$(cut -c1-260 $W/out | tr '\n' ' ') $(cat $W/err)"
t "kept" "$(plutil -extract CFBundleShortVersionString raw ~/Library/Application\ Support/thirdhand/$id/thirdhand.app/Contents/Info.plist)"
t "the same again" "$($P update $W/2.zip 2>&1)"
t "an older one" "$($P update $W/1.zip 2>&1)"

part "A new version that never answers"
from=$(ms); t "update" "$($P update $W/3.zip 2>&1)"; t "it took, ms" "$(( $(ms) - from ))"
t "running" "$($P running 2>&1), in the app $(here)"
t "the next look" "$(look)"

part "An update that is killed halfway"
after() { # <what>: what is there, and whether it answers
  local at=$(here) k=no from said; known && k=yes; from=$(ms); said=$($P running 2>&1)
  t "$1" "in the app $at, known to launchd: $k; answers: $said after $(( $(ms) - from )) ms; whole: $(codesign --verify --deep --strict $A 2>&1 && echo yes)"
}
kill_when() { # <what> <condition>
  fresh; $P update $W/2.zip > /dev/null 2>&1 & local p=$! i
  sleep 0.05
  for i in $(seq 3000); do eval "$2" && break; kill -0 $p 2>/dev/null || break; done
  kill -9 $p 2>/dev/null; wait $p 2>/dev/null; sleep 0.3; after "$1"
}
new() { grep -q '<string>0.2.1<' $A/Contents/Info.plist 2>/dev/null; }
fresh; from=$(ms); $P update $W/2.zip > /dev/null; whole=$(( $(ms) - from )); echo "a whole update takes $whole ms"
kill_when "when launchd has let go" '! known'
kill_when "when they have changed places" 'new'
kill_when "when launchd knows the new one" 'new && known'
for i in 1 2 3 4 5 6 7 8 9 10; do
  fresh; $P update $W/2.zip > /dev/null 2>&1 & p=$!
  perl -e "select undef, undef, undef, $whole*$i/11000"; kill -9 $p 2>/dev/null; wait $p 2>/dev/null; sleep 0.3
  after "after $(( whole * i / 11 )) ms"
done
t "and another update after that" "$(fresh; $P update $W/2.zip 2>&1)"
$P quit; $P unregister
exit 0
