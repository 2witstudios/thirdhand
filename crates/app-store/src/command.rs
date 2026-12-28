//! The command line of `app-store`.

use std::io::{stdin, stdout};
use std::process::ExitCode;

use crate::apple::Pace;
use crate::mcp::Tools;
use crate::programs::Programs;
use crate::secrets::Secrets;
use crate::{Outside, run};

/// Does what the command line says.
pub fn command() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["mcp"] {
        return mcp();
    }
    let env = |name: &str| std::env::var(name).ok();
    let outside = Outside {
        env: &env,
        wire: None,
        pace: Pace::default(),
        now: &crate::moment::now,
        person: None,
        hidden: Secrets::default(),
        programs: Programs::default(),
        keeps: crate::kept::folder(),
        page: None,
    };
    ExitCode::from(run(&args, &outside, &mut |line| println!("{line}")))
}

/// Where the secrets come from: a pipe that whoever starts this has open for it as number 3.
const PIPE: &str = "/dev/fd/3";

fn mcp() -> ExitCode {
    let secrets = std::fs::read_to_string(PIPE).map_err(|e| {
        format!(
            "app-store mcp gets its secrets over a pipe, as file descriptor 3, and never as variables, which other \
             programs can read. There is none: {e}"
        )
    });
    let tools = secrets.and_then(|s| {
        Tools::new(
            &s,
            (None, Programs::default()),
            Pace::default(),
            &crate::moment::now,
            crate::kept::folder(),
        )
    });
    match tools {
        Ok(tools) => {
            tools.serve(stdin().lock(), stdout());
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(4)
        }
    }
}
