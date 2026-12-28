//! `app-store` by itself. In thirdhand.app it is started by a `main` that first sees to it that it has no permission to
//! use other apps.

fn main() -> std::process::ExitCode {
    app_store::command()
}
