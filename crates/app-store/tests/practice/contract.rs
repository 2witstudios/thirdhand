//! What PurePoint looks at before it hands over the key (`own_tools/app_store.rs` there): the place of the program, its
//! identifier, the hardened runtime, and no entitlement that lets others inside. `build.sh` and `sign.sh` run as they
//! are, with stand-ins for what compiles and signs. How the key comes is in `program.rs`.
//!
//! PurePoint also wants a Developer ID and its own team, and this doesn't show that: it signs for nobody. The release does, as
//! `certificate.sh` stops at another team, for `app-store.app` as for the app around it.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::bench::Desk;
use crate::made_up;

/// PurePoint's words. Whoever changes one here has to change it there first, in a release.
const PLACE: &str = "/Applications/thirdhand.app/Contents/Helpers/app-store.app/Contents/MacOS/app-store";
const IDENTIFIER: &str = "dev.purepoint.thirdhand.app-store";

const STAND_INS: [(&str, &str); 4] = [
    ("cargo", "echo '\"name\":\"thirdhand-mac\",\"version\":\"1.2.3\"'\n"),
    ("lipo", "for to; do :; done\necho made > \"$to\"\n"),
    ("plutil", ""),
    ("codesign", "echo \"$*\" >> \"${0%/*}/signed\"\necho 'flags=0x10002(adhoc,runtime)'\n"),
];

#[test]
fn the_program_is_the_one_that_purepoint_hands_the_key_to() {
    let desk = Desk::new();
    for (name, text) in STAND_INS {
        fs::write(desk.dir.join(name), format!("#!/bin/sh\n{text}")).unwrap();
        fs::set_permissions(desk.dir.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/mac/bundle");
    let app = desk.dir.join("thirdhand.app");
    for (script, args) in
        [("build.sh", [desk.dir.as_os_str(), "".as_ref()]), ("sign.sh", [app.as_os_str(), "-".as_ref()])]
    {
        let mut run = made_up::command("/bin/sh", &desk.dir);
        run.env("PATH", format!("{}:/usr/bin:/bin", desk.dir.display()));
        run.arg(bundle.join(script)).args(args.iter().filter(|a| !a.is_empty()));
        let ran = run.output().unwrap();
        assert!(ran.status.success(), "{script}: {}", String::from_utf8_lossy(&ran.stderr));
    }
    let program = desk.dir.join(PLACE.strip_prefix("/Applications/").unwrap());
    assert!(program.is_file());
    let about = fs::read_to_string(program.parent().unwrap().with_file_name("Info.plist")).unwrap();
    assert!(
        about.contains(&format!("<key>CFBundleIdentifier</key><string>{IDENTIFIER}</string>")),
        "{about}"
    );
    let signed = fs::read_to_string(desk.dir.join("signed")).unwrap();
    let own = signed.lines().find(|l| l.contains("--sign") && l.ends_with("/app-store.app")).unwrap();
    assert!(own.contains("--options runtime"), "{own}");
    assert!(!signed.contains("entitlements") && !signed.contains("--identifier"), "{signed}");
}
