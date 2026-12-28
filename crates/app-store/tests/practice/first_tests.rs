//! The first tests on a real account, `first-tests/run.sh`, with stand-ins for cargo and the tool. What they would do
//! at Apple they say first, and they do none of it before a yes that is typed.
#![cfg(unix)]

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

use crate::bench::{Desk, Ran};
use crate::made_up;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/first-tests/run.sh");
const ASKS: &[u8] = b"Type yes to go on: ";
/// Writes down each command and its brief, and says of the app what lies beside it.
const TOOL: &str = "#!/bin/sh\nd=${0%/debug/*}\necho \"$1\" >> \"$d/asked\"\ncp \"$2\" \"$d/brief-$1\"\n\
                    [ \"$1\" != status ] || /bin/cat \"$d/status\"\n[ ! -f \"$d/fail-$1\" ]\n";
const CARGO: &str = "#!/bin/sh\necho cargo >> \"$CARGO_TARGET_DIR/asked\"\n";
/// The key is read with it, and nothing else is.
const CAT: &str = "#!/bin/sh\necho key >> \"$CARGO_TARGET_DIR/asked\"\nexec /bin/cat \"$@\"\n";

/// What it says, and what cargo and the tool were asked. `typed` is typed in a terminal; without it there is none.
fn run(desk: &Desk, test: &str, typed: Option<&str>) -> (Ran, String) {
    run_with(desk, test, typed, &[])
}

fn run_with(desk: &Desk, test: &str, typed: Option<&str>, also: &[(&str, &str)]) -> (Ran, String) {
    let dir = desk.dir.display().to_string();
    fs::create_dir_all(desk.dir.join("debug")).unwrap();
    for (name, text) in [("cargo", CARGO), ("cat", CAT), ("debug/app-store", TOOL), ("key.p8", "made up")] {
        fs::write(desk.dir.join(name), text).unwrap();
        fs::set_permissions(desk.dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let _ = fs::remove_file(desk.dir.join("asked"));
    let mut run: Command = match typed {
        None => made_up::command("/bin/sh", &desk.dir),
        Some(_) => made_up::command("script", &desk.dir),
    };
    let line = format!("/bin/sh '{SCRIPT}' {test}");
    match typed {
        None => run.args([SCRIPT, test]),
        // It gives what it starts a terminal of its own.
        Some(_) if cfg!(target_os = "macos") => run.args(["-q", "/dev/null", "/bin/sh", "-c", &line]),
        Some(_) => run.args(["-qec", &line, "/dev/null"]),
    };
    run.env("PATH", format!("{dir}:/usr/bin:/bin:/usr/sbin:/sbin")).env("CARGO_TARGET_DIR", &dir);
    run.env("KEY_FILE", desk.dir.join("key.p8")).env("KEY_ID", "KEY1").env("ISSUER_ID", "issuer-1");
    run.env("BUNDLE_ID", "com.example.throwaway").env("TEAM_ID", "TEAM123456").env("LANGUAGE", "en-US");
    run.env("BUILD", "41").envs(also.iter().copied());
    run.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut run = run.spawn().unwrap();
    let (mut keys, mut out, mut said) = (run.stdin.take(), run.stdout.take().unwrap(), Vec::new());
    if typed.is_none() {
        // A yes that nobody typed.
        let _ = keys.take().unwrap().write_all(b"yes\n");
    }
    // Where the question goes into a file, nobody sees when to type.
    let mut typed = typed;
    if let Some(blind) = typed.take_if(|_| test.contains('>')) {
        keys.as_mut().unwrap().write_all(format!("{blind}\n").as_bytes()).unwrap();
    }
    let mut some = [0; 4096];
    while let Ok(n @ 1..) = out.read(&mut some) {
        let asked = said.ends_with(ASKS);
        said.extend_from_slice(&some[..n]);
        // Typed when it is asked, as a person does, and the terminal stays open.
        if let Some(typed) = typed.filter(|_| !asked && said.ends_with(ASKS)) {
            keys.as_mut().unwrap().write_all(format!("{typed}\n").as_bytes()).unwrap();
        }
    }
    let ran = run.wait_with_output().unwrap();
    said.extend(ran.stderr);
    let said = String::from_utf8_lossy(&said).into_owned();
    let code = u8::try_from(ran.status.code().unwrap()).unwrap();
    let asked = fs::read_to_string(desk.dir.join("asked")).unwrap_or_default();
    (Ran { code, said }, asked.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[test]
fn nothing_happens_before_a_yes_that_is_typed() {
    let desk = Desk::new();
    for (test, what) in [
        ("sign", "This Mac's keychain gets the development certificate"),
        ("pictures", "gets one plain picture in the asset library of com.example.throwaway"),
        ("upload", "one throwaway build, for good: number 41 of version 1.0 of com.example.throwaway"),
    ] {
        let (ran, asked) = run(&desk, test, None);
        assert!(ran.code == 2 && asked.is_empty(), "{asked}: {}", ran.said);
        assert!(ran.said.contains(what) && ran.said.contains("in a terminal"), "{}", ran.said);
        for no in ["no", "", "y"] {
            let (ran, asked) = run(&desk, test, Some(no));
            assert!(ran.code == 0 && asked.is_empty(), "{asked}: {}", ran.said);
            assert!(ran.said.contains(what) && ran.said.contains("Nothing was done"), "{}", ran.said);
        }
    }
}

#[test]
fn a_throwaway_build_is_signed_and_sent_and_never_submitted() {
    let desk = Desk::new();
    let status = desk.dir.join("status");
    fs::write(&status, "com.example.throwaway 1.0: Apple has no such version\n").unwrap();
    let (ran, asked) = run(&desk, "upload", Some("yes"));
    assert!(ran.code == 0 && asked == "key cargo status build upload", "{asked}: {}", ran.said);
    let brief = fs::read_to_string(desk.dir.join("brief-upload")).unwrap();
    assert!(brief.contains("build = \"41\"") && !brief.contains('%'), "{brief}");
    assert_eq!(run(&desk, "sign", Some("yes")).1, "key cargo build");
    assert_eq!(run(&desk, "pictures", Some("yes")).1, "key cargo fill");

    // One that wasn't signed isn't sent, and nothing is signed for an app that isn't there or is out already.
    fs::write(desk.dir.join("fail-build"), "").unwrap();
    let (ran, asked) = run(&desk, "upload", Some("yes"));
    assert!(ran.code == 1 && asked == "key cargo status build", "{asked}: {}", ran.said);
    fs::remove_file(desk.dir.join("fail-build")).unwrap();
    for (said, goes_on) in [
        ("1.0 build 40: version PREPARE_FOR_SUBMISSION, submission NONE, sent NONE, rejected NONE", true),
        (
            "1.0 build 40: version READY_FOR_DISTRIBUTION, submission COMPLETE, sent NONE, rejected NONE",
            false,
        ),
        (
            "1.0 build 40: version REJECTED, submission PREPARE_FOR_SUBMISSION, sent NONE, rejected NONE",
            false,
        ),
        ("1.0: not read. There is no such app", false),
        ("1.0: a sentence that nobody knows", false),
        ("", false),
    ] {
        fs::write(&status, format!("com.example.throwaway {said}\n")).unwrap();
        let (ran, asked) = run(&desk, "upload", Some("yes"));
        let (code, all) =
            if goes_on { (0, "key cargo status build upload") } else { (4, "key cargo status") };
        assert!(ran.code == code && asked == all, "{said}: {asked}: {}", ran.said);
    }
}

/// What goes into the brief and onto the screen can neither change what is done nor hide it, and the key isn't where a
/// push would take it along.
#[test]
fn what_it_is_given_is_looked_at_before_anything_is_said() {
    let desk = Desk::new();
    let inside = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let odd = ["a/b", "a\nversion = \"2.0\"", "\u{1b}[2Ja", "a b", "a_b", "é", "a&b", ""];
    let names = ["BUNDLE_ID", "KEY_ID", "ISSUER_ID", "TEAM_ID", "LANGUAGE", "BUILD"];
    let all = names.iter().flat_map(|name| odd.map(|value| (*name, value)));
    for (name, value) in all.chain([("BUILD", "1.2"), ("KEY_FILE", inside), ("KEY_FILE", "/nowhere")]) {
        let (ran, asked) = run_with(&desk, "upload", None, &[(name, value)]);
        assert!(ran.code == 2 && asked.is_empty(), "{name} {value:?}: {asked}: {}", ran.said);
        assert!(ran.said.contains(name) && !ran.said.contains("What it does"), "{name}: {}", ran.said);
    }
}

/// A yes to something that went into a file, and that nobody read.
#[test]
fn a_yes_counts_only_where_the_question_can_be_read() {
    let desk = Desk::new();
    let log = desk.dir.join("log");
    let (ran, asked) = run(&desk, &format!("upload > '{}'", log.display()), Some("yes"));
    assert!(ran.code == 2 && asked.is_empty(), "{asked}: {}", ran.said);
    assert!(fs::read_to_string(log).unwrap().contains("throwaway build"));
}
