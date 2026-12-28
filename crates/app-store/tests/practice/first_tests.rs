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
                    [ \"$1\" != status ] || cat \"$d/status\"\n[ ! -f \"$d/fail-$1\" ]\n";
const CARGO: &str = "#!/bin/sh\necho cargo >> \"$CARGO_TARGET_DIR/asked\"\n";

/// What it says, and what cargo and the tool were asked. `typed` is typed in a terminal; without it there is none.
fn run(desk: &Desk, test: &str, typed: Option<&str>) -> (Ran, String) {
    let dir = desk.dir.display().to_string();
    fs::create_dir_all(desk.dir.join("debug")).unwrap();
    for (name, text) in [("cargo", CARGO), ("debug/app-store", TOOL), ("key.p8", "made up")] {
        fs::write(desk.dir.join(name), text).unwrap();
        fs::set_permissions(desk.dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let _ = fs::remove_file(desk.dir.join("asked"));
    let mut run: Command = match typed {
        None => made_up::command("/bin/sh", &desk.dir),
        Some(_) => made_up::command("script", &desk.dir),
    };
    match typed {
        None => run.args([SCRIPT, test]),
        // It gives what it starts a terminal of its own.
        Some(_) if cfg!(target_os = "macos") => run.args(["-q", "/dev/null", "/bin/sh", SCRIPT, test]),
        Some(_) => run.args(["-qec", &format!("/bin/sh '{SCRIPT}' {test}"), "/dev/null"]),
    };
    run.env("PATH", format!("{dir}:/usr/bin:/bin:/usr/sbin:/sbin")).env("CARGO_TARGET_DIR", &dir);
    run.env("KEY_FILE", desk.dir.join("key.p8")).env("KEY_ID", "KEY1").env("ISSUER_ID", "issuer-1");
    run.env("BUNDLE_ID", "com.example.throwaway").env("TEAM_ID", "TEAM123456").env("LANGUAGE", "en-US");
    run.env("BUILD", "41").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut run = run.spawn().unwrap();
    let (mut keys, mut out, mut said) = (run.stdin.take(), run.stdout.take().unwrap(), Vec::new());
    if typed.is_none() {
        // A yes that nobody typed.
        let _ = keys.take().unwrap().write_all(b"yes\n");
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
        assert!(ran.said.contains(what) && ran.said.contains("typed in a terminal"), "{}", ran.said);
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
    assert!(ran.code == 0 && asked == "cargo status build upload", "{asked}: {}", ran.said);
    let brief = fs::read_to_string(desk.dir.join("brief-upload")).unwrap();
    assert!(brief.contains("build = \"41\"") && !brief.contains('%'), "{brief}");
    assert_eq!(run(&desk, "sign", Some("yes")).1, "cargo build");
    assert_eq!(run(&desk, "pictures", Some("yes")).1, "cargo fill");

    // An app that isn't there gets nothing signed, and one that wasn't signed isn't sent.
    fs::write(desk.dir.join("fail-build"), "").unwrap();
    let (ran, asked) = run(&desk, "upload", Some("yes"));
    assert!(ran.code == 1 && asked == "cargo status build", "{asked}: {}", ran.said);
    fs::write(&status, "com.example.throwaway 1.0: not read. There is no such app\n").unwrap();
    let (ran, asked) = run(&desk, "upload", Some("yes"));
    assert!(ran.code == 4 && asked == "cargo status", "{asked}: {}", ran.said);
}
