#!/bin/sh
# Breaks each rule on purpose and sees `check.sh` fail for that reason. Works on a copy.
#   ./breaks.sh                every break
#   ./breaks.sh --here <name>  leaves one break in this folder, to push and watch CI fail
set -eu
cd "$(dirname "$0")"

all="format lint name unsafe long dependencies reason shipped licence vulnerability secret personal test"

# What each does to the code, the part of check.sh that has to notice, and what it has to say.
break_it() {
  engine=crates/engine/src/lib.rs
  case $1 in
    format) echo 'fn  a( ) { }' >> $engine; part=fmt says='Diff in' ;;
    lint) printf '\n/// Never what you want.\npub fn a(x: Option<u8>) -> u8 {\n    x.unwrap()\n}\n' >> $engine; part=lint says='used `unwrap()`' ;;
    name) printf '// Safari does this differently.\n' >> $engine; part=rules says='the engine names "Safari"' ;;
    unsafe) printf '\n/// Never here.\npub fn a() {\n    unsafe {}\n}\n' >> $engine; part=rules says='`unsafe` outside the platform crates' ;;
    long) yes '// one more line' | head -401 > crates/engine/src/long.rs; part=rules says='401 lines, and 400 is the most' ;;
    dependencies) add "$(for i in 1 2 3 4 5 6 7 8 9 10 11; do echo "a$i = \"1\" # a reason"; done)"; part=direct says='direct dependencies, and 10 is the most' ;;
    reason) add 'itoa = "1"'; part=direct says='"itoa" has no reason' ;;
    shipped) mkdir -p crates/engine/src/m; for i in $(seq 40); do yes '// one more line' | head -400 > crates/engine/src/m/$i.rs; done; part=rules says='shipped lines, and 15000 is the most' ;;
    licence) mkdir -p crates/copyleft/src; echo '//! Ours to use, not to pass on.' > crates/copyleft/src/lib.rs
      printf '[package]\nname = "copyleft"\nversion = "0.2.0"\nedition = "2024"\nlicense = "GPL-3.0-only"\n[lints]\nworkspace = true\n' > crates/copyleft/Cargo.toml; part=locked says='GPL-3.0' ;;
    # RUSTSEC-2020-0071
    vulnerability) add 'time = "=0.1.43" # an old one'; part=locked says='RUSTSEC' ;;
    secret) printf 'token = "%s_%s"\n' ghp x7Kq2mVb9TzR4wLp8YnD3cHs6JfG1aUe5XoB > notes.txt; part=secrets says='leaks found' ;;
    personal) printf 'Ask ada@%s.dev\n' lovelace > notes.txt; part=rules says='an email address' ;;
    test) printf '\n#[test]\nfn a() {\n    assert_eq!(1, 2);\n}\n' >> $engine; part=tests says='FAILED' ;;
    *) echo "no break called $1; there are: $all" >&2; exit 2 ;;
  esac
}
# Puts lines under [dependencies] of the engine.
add() {
  toml=crates/engine/Cargo.toml
  grep -q '^\[dependencies\]' $toml || printf '\n[dependencies]\n' >> $toml
  { sed '/^\[dependencies\]/q' $toml; printf '%s\n' "$1"; sed '1,/^\[dependencies\]/d' $toml; } > c.tmp; mv c.tmp $toml
}

# A break in a manifest can't be built, or would first have to be locked.
notice() {
  case $1 in
    direct) "$rules" ;;
    locked) cargo update --workspace --quiet; ./check.sh supply ;;
    *) ./check.sh "$1" ;;
  esac
}

if [ "${1:-}" = --here ]; then break_it "$2"; exit; fi

cargo build --quiet --locked -p rules
copy=$(mktemp -d); trap 'rm -rf "$copy"' EXIT
cp "${CARGO_TARGET_DIR:-target}/debug/rules" "$copy/rules"; rules=$copy/rules
missed=0
for name in ${*:-$all}; do
  rm -rf "$copy/w"; mkdir "$copy/w"
  { git ls-files --cached --others --exclude-standard; } | while read -r f; do [ -f "$f" ] && echo "$f"; done | tar -cf - -T - | tar -xf - -C "$copy/w"
  if (cd "$copy/w"; export CARGO_TARGET_DIR="$copy/target"; break_it "$name"
      ! notice "$part" > "$copy/said" 2>&1 && grep -q -- "$says" "$copy/said"); then echo "noticed  $name"
  else echo "MISSED   $name"; tail -20 "$copy/said"; missed=1; fi
done
exit $missed
