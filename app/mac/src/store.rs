//! `app-store` as it is in thirdhand.app: the same tool, and never with the permission to use other apps. PurePoint gives
//! it a key that reaches every app of a team, so it mustn't also be a way to the person's screen.

use std::process::ExitCode;

fn main() -> ExitCode {
    // Before anything else, above all before the key.
    #[cfg(target_os = "macos")]
    if let Err(why) = mac_app::loose::without_permission() {
        eprintln!("app-store: {why}");
        return ExitCode::from(5);
    }
    app_store::command()
}
