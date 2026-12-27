//! The program itself, with stand-ins for Xcode's programs that write down what they were asked.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use crate::bench::{Desk, Ran};
use crate::client::{Client, yes};
use crate::made_up::{self, NAMES};
use crate::program::with_stand_ins;
use crate::secrets::clean;
use asc::api::{Fake, key};

/// The rest of it, after what `noting` puts first.
const XCODEBUILD: &str = r#"echo "$*" >> "$d/args"
what=export; [ "$1" = archive ] && what=archive
while [ $# -gt 0 ]; do
  case $1 in
    -archivePath) archive=$2 ;;
    -exportPath) to=$2 ;;
    -exportOptionsPlist) cp "$2" "$d/options" ;;
    -authenticationKeyPath) ls -l "$2" | cut -c1-10 >> "$d/mode"; cat "$2" > "$d/key"; echo "$2" > "$d/keypath" ;;
    MARKETING_VERSION=*) version=${1#*=} ;;
    CURRENT_PROJECT_VERSION=*) build=${1#*=} ;;
  esac
  shift
done
if [ -f "$d/slow" ]; then echo $$ > "$d/building"; exec sleep 30; fi
if [ -f "$d/fail-$what" ]; then cat "$d/fail-$what"; exit 65; fi
if [ $what = archive ]; then
  mkdir -p "$archive"
  [ -f "$d/fixed" ] && version=$(cat "$d/fixed")
  echo "{\"CFBundleIdentifier\":\"com.example.notes\",\"CFBundleShortVersionString\":\"$version\",\"CFBundleVersion\":\"$build\"}" > "$archive/Info.plist"
else
  mkdir -p "$to"; echo "package $(date +%N) $$" > "$to/Notes.$(cat "$d/kind" 2>/dev/null || echo ipa)"
fi
"#;
const PLUTIL: &str = "for last; do :; done\ncat \"$last\"\n";
const SH: &str = "echo SH >> \"$d/env\"\nexec /bin/sh \"$@\"\n";
const PS: &str =
    "[ \"$1\" = -p ] && exec /bin/ps \"$@\"\necho /sbin/launchd\ncat \"$d/running\" 2>/dev/null; true\n";

/// A stand-in that writes down the names of its variables first.
fn noting(text: &str) -> String {
    format!("#!/bin/sh\nd=$(dirname \"$0\")\n{NAMES} >> \"$d/env\"\n{text}")
}

pub(crate) fn desk(signing: &str) -> Desk {
    let project = format!(
        "[project]\npath = \"Notes.xcodeproj\"\nscheme = \"Notes\"\nteam_id = \"TEAM123456\"\nsigning = \"{signing}\"\n\n[encryption]"
    );
    let desk = Desk::new().with("[encryption]", &project);
    fs::create_dir(desk.dir.join("Notes.xcodeproj")).unwrap();
    for (name, text) in [("xcodebuild", XCODEBUILD), ("plutil", PLUTIL), ("ps", PS), ("sh", SH)] {
        fs::write(desk.dir.join(name), noting(text)).unwrap();
        fs::set_permissions(desk.dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    desk
}

pub(crate) fn build(desk: &Desk) -> Ran {
    let ran = command(desk).output().unwrap();
    let said = String::from_utf8_lossy(&[ran.stdout, ran.stderr].concat()).into_owned();
    let ran = Ran { code: u8::try_from(ran.status.code().unwrap()).unwrap(), said };
    clean(&ran);
    ran
}

fn command(desk: &Desk) -> Command {
    let mut run = with_stand_ins("build", &desk.dir.join("brief.toml"));
    run.env("ASC_KEY", key()).env("DEMO_NAME", "reviewer-1").env("DEMO_PASSWORD", "correct-horse-battery");
    // Nobody asked for these to be passed on.
    run.env("OTHER_KEY", "-----BEGIN PRIVATE KEY-----").env("DEVELOPER_DIR", "/nowhere");
    run
}

fn soon(what: &str, done: impl Fn() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("not within ten seconds: {what}");
}

#[test]
fn the_keys_file_goes_even_when_the_tool_is_killed() {
    let desk = desk("cloud");
    fs::write(desk.dir.join("slow"), "").unwrap();
    // What a run left when the Mac went off. No process has this number.
    let left = std::env::temp_dir().join("app-store-key-99999999");
    fs::create_dir_all(&left).unwrap();
    let mut tool = command(&desk).stdout(std::process::Stdio::null()).spawn().unwrap();
    soon("Xcode starts", || !read(&desk, "building").is_empty());
    let file = std::path::PathBuf::from(read(&desk, "keypath").trim());
    assert!(file.exists() && !left.exists());
    tool.kill().unwrap();
    tool.wait().unwrap();
    soon("the key's file goes", || !file.parent().unwrap().exists());
    made_up::command("/bin/kill", &desk.dir).arg(read(&desk, "building").trim()).status().unwrap();
}

fn read(desk: &Desk, name: &str) -> String {
    fs::read_to_string(desk.dir.join(name)).unwrap_or_default()
}

#[test]
fn archived_exported_and_ready_to_upload() {
    let desk = desk("cloud");
    build(&desk).ends(0, "Nothing was uploaded");
    let args = read(&desk, "args");
    let (archive, export) = args.split_once('\n').unwrap();
    for word in ["generic/platform=iOS", "MARKETING_VERSION=1.1", "CURRENT_PROJECT_VERSION=57", "=TEAM123456"]
    {
        assert!(archive.contains(word), "{word} in {archive}");
    }
    for part in [archive, export] {
        assert!(
            part.contains("-allowProvisioningUpdates") && part.contains("-authenticationKeyID KEY1"),
            "{part}"
        );
    }
    let options = read(&desk, "options");
    for word in
        ["app-store-connect", "<string>export</string>", "automatic", "VersionAndBuildNumber</key><false/>"]
    {
        assert!(options.contains(word), "{word} in {options}");
    }
    // What it made is what upload takes.
    let fake = Fake::new();
    desk.run("upload", &fake).ends(0, "at Apple and processed");
}

#[test]
fn a_mac_app_goes_the_same_way_as_a_pkg() {
    let desk = desk("local").with("platform = \"IOS\"", "platform = \"MAC_OS\"");
    // An .ipa is no Mac app's package.
    build(&desk).ends(1, "Xcode exported 0 .pkg files");
    fs::write(desk.dir.join("kind"), "pkg").unwrap();
    build(&desk).ends(0, "Notes.pkg");
    assert!(read(&desk, "args").contains("generic/platform=macOS"));
    let fake = Fake::new();
    desk.run("upload", &fake).ends(0, "at Apple and processed. It was uploaded now");
    let store = fake.store.borrow();
    let said = |kind: &str, name: &str| store.all(kind).next().unwrap().attributes[name].clone();
    assert_eq!(said("buildUploads", "platform"), "MAC_OS");
    assert_eq!(said("buildUploadFiles", "uti"), "com.apple.pkg");
}

/// What CI or another Mac made: only the package and what is written beside it have to come along.
#[test]
fn a_build_made_elsewhere_is_uploaded_here() {
    let (there, here) = (desk("cloud"), Desk::new());
    build(&there).ends(0, "Nothing was uploaded");
    let (from, to) = (there.dir.join("made/IOS-1.1-57"), here.dir.join("made/IOS-1.1-57"));
    fs::create_dir_all(to.join("export")).unwrap();
    for file in ["made.json", "export/Notes.ipa"] {
        fs::copy(from.join(file), to.join(file)).unwrap();
    }
    drop(there);
    let fake = Fake::new();
    here.run("upload", &fake).ends(0, "at Apple and processed. It was uploaded now");
    here.run("upload", &fake).ends(0, "It was there already");
}

#[test]
fn xcode_gets_the_key_as_a_file_only_and_only_while_it_runs() {
    let desk = desk("cloud");
    // So that looking for leftovers runs its program too.
    fs::create_dir_all(std::env::temp_dir().join("app-store-key-99999998")).unwrap();
    fs::write(desk.dir.join("fail-export"), "error: exportArchive Cloud signing permission error").unwrap();
    build(&desk).ends(1, "may not use the certificate Apple keeps");
    assert_eq!(read(&desk, "key"), key());
    assert_eq!(read(&desk, "mode"), "-rw-------\n-rw-------\n");
    assert!(!std::path::Path::new(read(&desk, "keypath").trim()).exists(), "the key's file is left");
    let line = key().lines().nth(1).unwrap().to_owned();
    assert!(read(&desk, "env").contains("\nSH\n"), "the guard is looked at too");
    for place in ["args", "env"] {
        let text = read(&desk, place);
        for secret in
            [line.as_str(), "correct-horse", "reviewer-1", "ASC_KEY", "SECRET", "OTHER_KEY", "DEVELOPER_DIR"]
        {
            assert!(!text.contains(secret), "{secret} in {place}");
        }
    }
}

#[test]
fn a_failure_is_named_or_quoted() {
    let desk = desk("local");
    let words = "Notes.swift:3:1: error: cannot find 'x' in scope\n** ARCHIVE FAILED **\n";
    fs::write(desk.dir.join("fail-archive"), words).unwrap();
    build(&desk).ends(1, "xcode   Notes.swift:3:1: error: cannot find 'x' in scope");
    fs::remove_file(desk.dir.join("fail-archive")).unwrap();
    let words = "error: exportArchive No signing certificate \"iOS Distribution\" found\n\
                 error: exportArchive No profiles for 'com.example.notes' were found\n";
    fs::write(desk.dir.join("fail-export"), words).unwrap();
    let ran = build(&desk).ends(1, "problem this Mac has no certificate to sign for the store");
    assert!(ran.said.contains("problem there is no App Store provisioning profile"), "{}", ran.said);
    assert!(!read(&desk, "args").contains("authenticationKey"), "only cloud signing needs the key");
    assert!(!desk.dir.join("made/IOS-1.1-57/made.json").exists());
}

#[test]
fn an_archive_with_other_numbers_is_refused() {
    let desk = desk("local");
    fs::write(desk.dir.join("fixed"), "1.0").unwrap();
    build(&desk).ends(1, "write $(MARKETING_VERSION) there");
}

#[test]
fn unsigned_only_shows_that_it_builds() {
    let desk = desk("none");
    build(&desk).ends(0, "Unsigned, it can't be exported");
    let args = read(&desk, "args");
    assert!(args.contains("CODE_SIGNING_ALLOWED=NO") && !args.contains("-exportArchive"), "{args}");
}

#[test]
fn an_app_that_runs_here_is_not_built_here() {
    let desk = desk("local");
    let app = desk.dir.join("Notes.app/Contents");
    fs::create_dir_all(app.join("MacOS")).unwrap();
    fs::write(app.join("Info.plist"), "com.example.notes\n").unwrap();
    fs::write(desk.dir.join("running"), format!("{}/MacOS/daemon\n", app.display())).unwrap();
    build(&desk).ends(2, "a build could replace it");
    assert_eq!(read(&desk, "args"), "");
}

#[test]
fn gaps_are_questions() {
    let fake = Fake::new();
    Desk::new().run("build", &fake).ends(2, "project: which Xcode project and scheme");
    desk("maybe").run("build", &fake).ends(2, "project.signing: cloud");
    desk("cloud").with("issuer_id = \"issuer-1\"\n", "").run("build", &fake).ends(2, "needs a team key");
    desk("cloud").with("team_id = \"TEAM123456\"\n", "").run("build", &fake).ends(2, "project.team_id");
    desk("local").with("Notes.xcodeproj", "Gone.xcodeproj").run("build", &fake).ends(2, "there is no");
    desk("local").with("\"57\"", "\"57b\"").run("build", &fake).ends(2, "isn't one to three numbers");
    assert_eq!(*fake.log.borrow(), Vec::<String>::new());
}

/// Whatever yes a test gives: without a stand-in it ends right there, and the real `xcodebuild` of this Mac isn't
/// started.
#[test]
#[should_panic(expected = "a test would start xcodebuild, and there is no stand-in for it")]
fn no_test_reaches_the_real_xcode() {
    let desk = desk("none");
    fs::remove_file(desk.dir.join("xcodebuild")).unwrap();
    desk.run("build", &Fake::new());
}

/// The same for a client's yes, which ends on another thread.
#[test]
#[should_panic(expected = "it broke")]
fn no_yes_in_a_chat_reaches_the_real_xcode() {
    Client::new(Fake::new()).run(&desk("none"), "build", &mut yes);
}
