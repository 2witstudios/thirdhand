#!/bin/bash
# Only on a hosted Mac: certificate.sh and sign.sh as they are at the release's commit, on a small app of the same shape.
set -u
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || exit 1
w=$(mktemp -d); app=$w/thirdhand.app; store=$app/Contents/Helpers/app-store.app
echo "== the image"; sw_vers -productVersion; xcrun notarytool --version; spctl --status
security find-certificate -a -c "Developer ID Certification Authority" /Library/Keychains/System.keychain | grep -c '"labl"'
echo 'int main(void){return 0;}' > "$w/m.c"
for one in "$app thirdhand dev.purepoint.thirdhand" "$store app-store dev.purepoint.thirdhand.app-store"; do
  set -- $one; mkdir -p "$1/Contents/MacOS"
  clang -arch arm64 -arch x86_64 -o "$1/Contents/MacOS/$2" "$w/m.c"
  plutil -create xml1 "$1/Contents/Info.plist"
  for pair in "CFBundleExecutable $2" "CFBundleIdentifier $3" "CFBundlePackageType APPL"; do plutil -insert ${pair% *} -string "${pair#* }" "$1/Contents/Info.plist"; done
done
printf '[req]\ndistinguished_name=d\nx509_extensions=x\nprompt=no\n[d]\nCN=Developer ID Application: rehearsal\n[x]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n' > "$w/c.cnf"
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -config "$w/c.cnf" -keyout "$w/c.key" -out "$w/c.pem" 2> /dev/null
/usr/bin/openssl pkcs12 -export -inkey "$w/c.key" -in "$w/c.pem" -out "$w/c.p12" -passout pass:rehearsal
export CERTIFICATE_PASSWORD=rehearsal
go() { # <what> <base64> <team>
  CERTIFICATE=$2 TEAM=$3 app/mac/bundle/certificate.sh "$app" > "$w/said" 2>&1; echo "$1: exit $?"; sed 's/^/   /' "$w/said" | tail -6
}
echo "== as it is, the certificate not trusted"; go "one line" "$(base64 -i "$w/c.p12")" "not set"
echo "== trusted here"; sudo security add-trusted-cert -d -r trustRoot -p codeSign -k /Library/Keychains/System.keychain "$w/c.pem"
go "one line" "$(base64 -i "$w/c.p12")" "not set"
go "lines of 76" "$(base64 -b 76 -i "$w/c.p12")" "not set"
go "another team" "$(base64 -i "$w/c.p12")" "ABCDE12345"
CERTIFICATE_PASSWORD=wrong go "wrong password" "$(base64 -i "$w/c.p12")" "not set"
echo "== what codesign says"; codesign -d --verbose=2 "$app" 2>&1 | cut -c1-120
echo "== the check of the team, 1000 times on a signed app, with pipefail as in certificate.sh"
end=$((SECONDS + 60)); n=0 bad=0
while [ $n -lt 1000 ] && [ $SECONDS -lt $end ]; do n=$((n + 1)); bash -c 'set -o pipefail; codesign -d --verbose=2 "$1" 2>&1 | grep -qx "TeamIdentifier=not set"' _ "$app" || bad=$((bad + 1)); done
echo "tries $n, false refusals $bad"
echo "== the packing"; ditto -c -k --keepParent "$app" "$w/z.zip"; unzip -l "$w/z.zip" | tail -20
