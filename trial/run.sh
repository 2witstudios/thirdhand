#!/bin/bash
# The trial, on a hosted Mac only: it registers agents, brings apps forward and writes the permission itself.
set -u
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on GitHub's hosted machines"; exit 1; }
cd "$(dirname "$0")"; mkdir -p /tmp/trial; W=/tmp/trial
db="/Library/Application Support/com.apple.TCC/TCC.db"
t() { printf '%-58s %s\n' "$1" "${*:2}"; }
part() { printf '\n## %s\n' "$1"; }
id=dev.purepoint.trial; A=/Applications/thirdhand.app; P=$A/Contents/MacOS/thirdhand

cert() { # <name>: a certificate for signing, made here and thrown away with the machine; prints its hash
  printf '[req]\ndistinguished_name=d\nx509_extensions=x\nprompt=no\n[d]\nCN=%s\n[x]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n' "$1" > $W/$1.cnf
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -config $W/$1.cnf -keyout $W/$1.key -out $W/$1.pem 2>/dev/null
  /usr/bin/openssl pkcs12 -export -inkey $W/$1.key -in $W/$1.pem -out $W/$1.p12 -passout pass:trial
  security import $W/$1.p12 -k $W/k.keychain-db -P trial -T /usr/bin/codesign >/dev/null
  /usr/bin/openssl x509 -in $W/$1.pem -outform der | shasum | cut -c1-40 | tr a-f A-F
}
allow() { # <identifier> <requirement>: as the switch in System Settings would
  csreq -r "=$2" -b $W/req
  sudo sqlite3 "$db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, csreq, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$1', 0, 2, 4, 1, X'$(xxd -p $W/req | tr -d '\n')', 0, 'UNUSED', 0);"
  sudo pkill -x tccd; sleep 1
}
dr() { codesign -d -r- "$1" 2>/dev/null | sed -n 's/^#* *designated => //p'; }
running() { pgrep -f "$1/Contents/MacOS/thirdhand serve" | tr '\n' ' '; }

sw_vers -productVersion; uname -m

part "Ad hoc signature: SMAppService"
B=/Applications/thirdhand-adhoc.app
sh make.sh $B $id.adhoc 1 - 2>/dev/null; Q=$B/Contents/MacOS/thirdhand
t "before" "$($Q status)"
t "register from the command line" "$($Q register)"
t "first message starts it" "$($Q ask facts)"
allow $id.adhoc "$(dr $B)"
t "permission given while it runs" "$($Q ask facts)"
sh make.sh $W/adhoc2.app $id.adhoc 2 - 2>/dev/null
t "another build, swapped by the first" "$($Q swap $W/adhoc2.app | tr '\n' ';')"
t "its permission (ad hoc, so none expected)" "$($Q ask facts)"
t "unregister" "$($Q unregister)"

part "Ad hoc signature: a plist by hand"
L=~/Library/LaunchAgents/$id.hand.plist; mkdir -p ~/Library/LaunchAgents
sh make.sh /Applications/thirdhand-hand.app $id.hand 1 - 2>/dev/null; H=/Applications/thirdhand-hand.app/Contents/MacOS/thirdhand
allow $id.hand "$(dr /Applications/thirdhand-hand.app)"
sed "s|<key>BundleProgram</key><string>[^<]*|<key>AssociatedBundleIdentifiers</key><string>$id.hand</string><key>Program</key><string>$H|" /Applications/thirdhand-hand.app/Contents/Library/LaunchAgents/$id.hand.plist > $L
t "bootstrap" "$(launchctl bootstrap gui/$(id -u) $L 2>&1 && echo yes)"
t "first message starts it" "$($H ask facts)"
launchctl bootout gui/$(id -u)/$id.hand

part "A certificate that stays the same"
security create-keychain -p trial $W/k.keychain-db; security unlock-keychain -p trial $W/k.keychain-db; security set-keychain-settings $W/k.keychain-db
one=$(cert ours); two=$(cert theirs)
security set-key-partition-list -S apple-tool:,apple:,codesign: -k trial $W/k.keychain-db >/dev/null 2>&1
security list-keychains -d user -s $W/k.keychain-db login.keychain-db
sh make.sh $A $id 1 $one $one 2>&1 | grep -v replacing
sh make.sh $W/2.app $id 2 $one $one 2>&1 | grep -v replacing
sh make.sh $W/3.app $id 3 $two $two 2>&1 | grep -v replacing
t "its requirement" "$(dr $A)"
t "app-store's" "$(dr $A/Contents/MacOS/app-store)"
t "register version 1" "$($P register)"
t "running after registering" "[$(running $A)]"
t "started by launchctl kickstart" "$(launchctl kickstart gui/$(id -u)/$id 2>&1 && sleep 1; running $A)"
t "without the permission" "$($P ask facts)"
allow $id "$(dr $A)"
t "permission given while it runs" "$($P ask facts)"

part "Who has the permission"
t "the list helper, its child" "$($P ask child)"
t "app-store, started by thirdhand, not loose" "$($P ask store)"
t "app-store, started by thirdhand, loose" "$($P ask store-loose)"
t "app-store, started by this shell, not loose" "$($A/Contents/MacOS/app-store facts)"
t "app-store, started by this shell, loose" "$(printf made-up | $A/Contents/MacOS/app-store loose 3<&0)"

part "The front, from a program launchd started"
echo words > $W/words.txt; open -g -a TextEdit $W/words.txt; sleep 4; open -a Finder; sleep 1
t "TextEdit and back to Finder, ms" "$($P ask front)"
osascript -e 'quit app "TextEdit"' >/dev/null 2>&1 &

part "Update and going back"
t "swapped to version 2 by version 1" "$($P swap $W/2.app | tr '\n' ';')"
t "the old one ended in its own time" "$(cat $W/ended)"
t "version 2" "$($P ask facts)"
t "back to version 1 (now kept in $W/2.app)" "$($P swap $W/2.app | tr '\n' ';')"
t "version 1 again" "$($P ask facts)"
t "swapped under a running one, not registered again" "$($P swap $W/2.app quiet)"
t "who answers" "$($P ask facts)"
launchctl kill TERM gui/$(id -u)/$id; sleep 4
t "and after its end" "$($P ask facts)"
t "another's certificate, same identifier" "$($P swap $W/3.app | tr '\n' ';')"
t "version 3, no permission expected" "$($P ask facts)"
t "back to version 2" "$($P swap $W/3.app | tr '\n' ';')"
t "version 2 has it again" "$($P ask facts)"

part "A test copy beside it"
sh make.sh /Applications/thirdhand-test.app $id.test 9 $one $one 2>&1 | grep -v replacing; T=/Applications/thirdhand-test.app/Contents/MacOS/thirdhand
t "register" "$($T register)"
t "the test copy" "$($T ask facts)"
t "the stable copy" "$($P ask facts)"

part "The permission taken away while it runs"
sudo sqlite3 "$db" "DELETE FROM access WHERE client = '$id';"; sudo pkill -x tccd; sleep 1
t "after 1 s" "$($P ask facts)"
t "unregister" "$($P unregister)"
t "a message afterwards" "$($P ask facts)"
exit 0
