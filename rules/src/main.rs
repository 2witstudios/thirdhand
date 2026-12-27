//! `cargo run -p rules` checks the files; `cargo run -p rules -- commits <range>` checks commits.

use std::path::Path;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let found = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => rules::check(Path::new(".")),
        ["commits", range] => commits(range),
        _ => vec!["usage: rules [commits <range>]".to_owned()],
    };
    for f in &found {
        eprintln!("{f}");
    }
    if found.is_empty() {
        println!("rules: nothing broken");
        return ExitCode::SUCCESS;
    }
    ExitCode::FAILURE
}

/// Who wrote each commit and what it says. Its content is among the files.
fn commits(range: &str) -> Vec<String> {
    let out = Command::new("git").args(["log", "-z", "--format=%h%n%ae%n%ce%n%B", range]).output();
    match out {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            let each = text.split('\0').filter_map(|c| c.split_once('\n'));
            each.flat_map(|(hash, rest)| rules::personal(&format!("commit {hash}"), rest)).collect()
        }
        Ok(o) => vec![format!("commits: {}", String::from_utf8_lossy(&o.stderr).trim())],
        Err(e) => vec![format!("commits: git: {e}")],
    }
}
