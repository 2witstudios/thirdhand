//! The tool in a process of its own, with stand-ins for the system's programs. The program itself takes none, wherever
//! it is told to look, so this test's own program plays it.
#![cfg(unix)]

use std::path::Path;
use std::process::{Command, exit};

use app_store::apple::Pace;
use app_store::programs::Programs;
use app_store::{Outside, run};

/// Like `app-store <command> <brief>`, with the programs that lie beside the brief.
pub(crate) fn with_stand_ins(command: &str, brief: &Path) -> Command {
    let mut run = Command::new(std::env::current_exe().unwrap());
    run.args(["--exact", "program::the_tool", "--nocapture"]);
    run.env("TOOL_COMMAND", command).env("TOOL_BRIEF", brief);
    // Nobody listens there.
    through(&mut run, 9);
    run
}

/// The way to the internet goes to this port of this machine, so that no mistake in a test reaches Apple.
pub(crate) fn through(run: &mut Command, port: u16) {
    for name in ["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"] {
        run.env(name, format!("http://127.0.0.1:{port}"));
    }
    run.env_remove("no_proxy").env_remove("NO_PROXY");
}

/// Does nothing in an ordinary run of the tests.
#[test]
fn the_tool() {
    let Ok(command) = std::env::var("TOOL_COMMAND") else { return };
    let brief = std::env::var("TOOL_BRIEF").unwrap();
    let folder = Path::new(&brief).parent().unwrap();
    let programs = Programs::or_from(folder.to_owned());
    let env = |name: &str| std::env::var(name).ok();
    let now = &app_store::moment::now;
    let outside = Outside {
        env: &env,
        wire: None,
        pace: Pace::default(),
        now,
        person: None,
        hidden: app_store::secrets::Secrets::default(),
        programs,
        keeps: Some(folder.join("own").join("kept")),
    };
    exit(run(&[command, brief], &outside, &mut |line| println!("{line}")).into());
}
