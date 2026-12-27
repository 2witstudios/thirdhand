# What both parts of the trial use. W is a folder, db the permissions.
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
