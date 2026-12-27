//! The tool in a process of its own, with stand-ins for the system's programs. The program itself takes none, wherever
//! it is told to look, so this test's own program plays it.
#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio, exit};

use app_store::apple::Pace;
use app_store::programs::Programs;
use app_store::{Outside, run};
use asc::api::key;
use serde_json::json;

use crate::bench::Desk;
use crate::made_up;
use crate::secrets::clean;

/// Like `app-store <command> <brief>`, with the programs that lie beside the brief.
pub(crate) fn with_stand_ins(command: &str, brief: &Path) -> Command {
    let mut run = made_up::command(std::env::current_exe().unwrap(), brief.parent().unwrap());
    run.args(["--exact", "program::the_tool", "--nocapture"]);
    run.env("TOOL_COMMAND", command).env("TOOL_BRIEF", brief);
    run
}

/// Does nothing in an ordinary run of the tests.
#[test]
fn the_tool() {
    let Ok(command) = std::env::var("TOOL_COMMAND") else { return };
    let brief = std::env::var("TOOL_BRIEF").unwrap();
    let folder = Path::new(&brief).parent().unwrap();
    let programs = Programs::only_from(folder.to_owned());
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
        page: None,
    };
    exit(run(&[command, brief], &outside, &mut |line| println!("{line}")).into());
}

/// The program itself: the key comes over the pipe or not at all.
#[test]
fn the_key_comes_over_a_pipe_and_never_as_a_variable() {
    let desk = Desk::new();
    let start = |pipe: Option<&str>| {
        let file = desk.dir.join("pipe");
        let from = pipe.map_or("3<&-".to_owned(), |text| {
            fs::write(&file, text).unwrap();
            format!("3<'{}'", file.display())
        });
        let mut run = made_up::command("/bin/sh", &desk.dir);
        run.args(["-c", &format!("exec '{}' mcp {from}", env!("CARGO_BIN_EXE_app-store"))]);
        run.env("ASC_KEY", key()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut run = run.spawn().unwrap();
        let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "look", "arguments": {"command": "status", "brief": desk.dir.join("brief.toml")},
            "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}, "io.modelcontextprotocol/clientInfo": {"name": "tests"}}}});
        // It may have ended already. If not, it answers only while someone is there.
        let mut to = run.stdin.take().unwrap();
        let _ = writeln!(to, "{ask}");
        let mut line = String::new();
        BufReader::new(run.stdout.take().unwrap()).read_line(&mut line).unwrap();
        drop(to);
        let out = run.wait_with_output().unwrap();
        let said = line + &String::from_utf8(out.stderr).unwrap();
        clean(&crate::bench::Ran { code: 0, said: said.clone() });
        (out.status.code().unwrap(), said)
    };
    let (code, said) = start(None);
    assert!(code == 4 && said.contains("over a pipe"), "{said}");
    let (code, said) = start(Some(&key()));
    assert!(code == 4 && said.contains("isn't a JSON object"), "{said}");
    // The variable is there, and isn't taken.
    let (code, said) = start(Some("{}"));
    assert!(code == 0 && said.contains("the secret ASC_KEY didn't come over the pipe"), "{said}");
}
