//! The command line of `app-store`.

use std::process::ExitCode;

use app_store::apple::Pace;
use app_store::programs::Programs;
use app_store::{Outside, run};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |name: &str| std::env::var(name).ok();
    let now = &app_store::moment::now;
    let outside =
        Outside { env: &env, wire: None, pace: Pace::default(), now, programs: Programs::default() };
    ExitCode::from(run(&args, &outside, &mut |line| println!("{line}")))
}
