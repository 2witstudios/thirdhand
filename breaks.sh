#!/bin/sh
# Breaks each rule on purpose and sees `check.sh` fail for that reason. Works on a copy.
#   ./breaks.sh                every break
#   ./breaks.sh --here <name>  leaves one break in this folder, to push and watch CI fail
set -eu
cd "$(dirname "$0")"

all="format lint fault-gone fault-twice name unsafe long dependencies reason shipped shipped-apart shipped-xcode shipped-asking direction shipped-windows shipped-mac shipped-mac-app direction-mac licence vulnerability secret personal hidden hidden-secret test runaway untested"

# What each does to the code, the part of check.sh that has to notice, and what it has to say.
break_it() {
  engine=crates/engine/src/lib.rs
  case $1 in
    format) echo 'fn  a( ) { }' >> $engine; part=fmt says='Diff in' ;;
    lint) printf '\n/// Never what you want.\npub fn a(x: Option<u8>) -> u8 {\n    x.unwrap()\n}\n' >> $engine; part=lint says='used `unwrap()`' ;;
    fault-gone) sed 's/ && !old_news/ \&\& !older_news/' crates/engine/src/receipt.rs > c.tmp; mv c.tmp crates/engine/src/receipt.rs; part=faults says='receipt.rs says that 0 times, not once' ;;
    fault-twice) echo '// self.0.contains(&ticket)' >> crates/engine/src/watch.rs; part=faults says='watch.rs says that 2 times, not once' ;;
    name) printf '// Safari does this differently.\n' >> $engine; part=rules says='the engine names "Safari"' ;;
    unsafe) printf '\n/// Never here.\npub fn a() {\n    unsafe {}\n}\n' >> $engine; part=rules says='`unsafe` outside the platform crates' ;;
    long) yes '// one more line' | head -401 > crates/engine/src/long.rs; part=rules says='401 lines, and 400 is the most' ;;
    dependencies) for i in itoa ryu fnv hex either semver strsim smallvec bitflags cfg-if memchr; do add "$i = \"*\" # a reason"; done; part='locked rules' says='direct dependencies, and 10 is the most' ;;
    reason) add 'itoa = "1"'; part='locked rules' says='"itoa" has no reason' ;;
    shipped) too_many crates/engine MOST_SHIPPED 'the shared code' ;;
    shipped-apart) too_many crates/app-store '"crates/app-store/"' crates/app-store/ ;;
    shipped-xcode) too_many crates/xcode-build '"crates/xcode-build/"' crates/xcode-build/ ;;
    shipped-asking) too_many crates/asking '"crates/asking/"' crates/asking/ ;;
    # Under [dev-dependencies]: cargo itself refuses a circle under [dependencies], and not here.
    direction) printf '\n[dev-dependencies]\n# A reason.\napp-store = { path = "../app-store" }\n' >> crates/xcode-build/Cargo.toml; part='locked rules' says='and on no crate of ours it may' ;;
    shipped-windows) too_many app/windows '"app/windows/"' 'crates/windows/ and app/windows/' ;;
    shipped-mac) too_many crates/mac '"crates/mac/"' crates/mac/ ;;
    shipped-mac-app) too_many app/mac '"app/mac/"' 'crates/mac-app/ and app/mac/' ;;
    direction-mac) toml=crates/mac/Cargo.toml
      awk '{ print } /^\[dev-dependencies\]$/ { print "# A reason.\nmac-app = { path = \"../mac-app\" }" }' $toml > c.tmp; mv c.tmp $toml; part='locked rules' says='only app/mac/ may use' ;;
    licence) mkdir -p crates/copyleft/src; echo '//! Ours to use, not to pass on.' > crates/copyleft/src/lib.rs
      printf '[package]\nname = "copyleft"\nversion = "0.2.0"\nedition = "2024"\nlicense = "GPL-3.0-only"\n[lints]\nworkspace = true\n' > crates/copyleft/Cargo.toml; part='locked supply' says='GPL-3.0' ;;
    # RUSTSEC-2020-0071
    vulnerability) add 'time = "=0.1.43" # an old one'; part='locked supply' says='RUSTSEC' ;;
    secret) printf 'token = "%s_%s"\n' ghp x7Kq2mVb9TzR4wLp8YnD3cHs6JfG1aUe5XoB > notes.txt; part=secrets says='leaks found' ;;
    personal) printf 'Ask ada@%s.dev\n' lovelace > notes.txt; part=rules says='an email address' ;;
    # Tracked, in a folder that git would ignore otherwise.
    hidden) hide lib.rs '// Safari does this differently.'; part=rules says='the engine names "Safari"' ;;
    hidden-secret) hide notes.txt "$(printf 'token = "%s_%s"' ghp x7Kq2mVb9TzR4wLp8YnD3cHs6JfG1aUe5XoB)"; part=secrets says='leaks found' ;;
    test) printf '\n#[test]\nfn a() {\n    assert_eq!(1, 2);\n}\n' >> $engine; part=tests_lib says='FAILED' ;;
    # Ends by itself at 6 GB, or a limit that ends nothing would take the whole machine along.
    runaway) printf '\n#[test]\nfn a() {\n    let mut all = Vec::new();\n    for _ in 0..1_500 {\n        all.push(vec![1_u8; 1 << 22]);\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n' >> $engine; part=tests_lib says='without an end: a' ;;
    # Beside tests that are listed by hand, and not listed itself.
    untested) printf '#[test]\nfn a() {\n    assert_eq!(1, 2);\n}\n' > crates/windows/tests/left_out.rs; part=rules says='left_out.rs: no test target' ;;
    *) echo "no break called $1; there are: $all" >&2; exit 2 ;;
  esac
}
# Fills a folder's source past its limit, whatever is there already. The limit is the number at the end of the line of the
# rules that has $2 in it, and $3 is what the rules call that part.
too_many() {
  most=$(grep -F "$2" rules/src/lib.rs | sed -n 's/.* \([0-9][0-9_]*\)[;),]*$/\1/p' | tr -d _)
  [ "$most" -gt 0 ] || { echo "the rules have no limit for $3"; exit 2; }
  mkdir -p "$1/src/m"; for i in $(seq $((most / 400 + 1))); do yes '// one more line' | head -400 > "$1/src/m/$i.rs"; done
  part=rules says="shipped lines in $3, and $most is the most"
}
hide() {
  mkdir -p crates/engine/src/build; printf '%s\n' "$2" > crates/engine/src/build/$1
  git add -f crates/engine/src/build/$1
}
# Puts lines under [dependencies] of the engine.
add() {
  toml=crates/engine/Cargo.toml
  grep -q '^\[dependencies\]' $toml || printf '\n[dependencies]\n' >> $toml
  { sed '/^\[dependencies\]/q' $toml; printf '%s\n' "$1"; sed '1,/^\[dependencies\]/d' $toml; } > c.tmp; mv c.tmp $toml
}

# "locked" first: a break in a manifest changes the lock file, as it would for whoever wrote it.
notice() {
  case $1 in "locked "*) cargo update --workspace --quiet ;; esac
  ./check.sh "${1#locked }"
}

if [ "${1:-}" = --here ]; then break_it "$2"; exit; fi

# One break, in a copy and a build folder of its own, so that they can run side by side.
try() {
  copy=$(mktemp -d); trap 'rm -rf "$copy"' EXIT
  mkdir "$copy/w"
  git ls-files --cached --others --exclude-standard | while read -r f; do [ ! -f "$f" ] || echo "$f"; done | tar -cf - -T - | tar -xf - -C "$copy/w"
  cd "$copy/w"
  git init -q
  export CARGO_TARGET_DIR="$copy/target"
  break_it "$1"
  if ! notice "$part" > "$copy/said" 2>&1 && grep -q -- "$says" "$copy/said"; then echo "noticed  $1"
  else echo "MISSED   $1"; tail -20 "$copy/said"; return 1; fi
}

if [ "${1:-}" = --one ]; then try "$2"; exit; fi

printf '%s\n' ${*:-$all} | xargs -n 1 -P 4 ./breaks.sh --one
