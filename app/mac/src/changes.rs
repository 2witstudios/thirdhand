//! Installing thirdhand, updating it, and going back.

use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use mac_app::exchange::{self, Next};
use mac_app::{agent, place, socket};
use server::link::{self, Want};

type Said = Result<String, String>;

/// How long after it left off the app may still be exchanged. The process that stays begins again after 2 minutes.
const LEFT: Duration = Duration::from_secs(60);

const OWN: &str = env!("CARGO_PKG_VERSION");
const NEWEST: &str = "https://github.com/2witstudios/thirdhand/releases/latest/download/thirdhand-mac.zip";

/// Does one of these. Nothing if it is none.
pub(crate) fn change(args: &[&str]) -> Option<Said> {
    Some(match args {
        ["install"] => install(),
        ["update"] => update(None),
        ["update", zip] => update(Some(Path::new(zip))),
        ["back"] => back(),
        // What one version has the other do while they are exchanged.
        ["register"] => agent::register().map(|()| String::new()),
        ["unregister"] => agent::unregister().map(|()| String::new()),
        ["running"] => socket::started().and_then(|socket| ask(Want::Version, &socket)),
        _ => return None,
    })
}

fn install() -> Said {
    let app = place::app();
    // From a download macOS may run it at a place that is gone the next time.
    if !app.parent().is_some_and(|folder| folder.ends_with("Applications")) {
        return Err(format!("move {} into Applications first", app.display()));
    }
    agent::register()?;
    Ok(format!("claude mcp add thirdhand -- {}/Contents/MacOS/thirdhand mcp", app.display()))
}

fn run(program: &str, args: &[&Path]) -> Result<(), String> {
    let done = Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_owned()) }
}

fn update(zip: Option<&Path>) -> Said {
    let turn = exchange::turn()?;
    let folder = place::before(&place::id()?)?.join("next");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let zip: PathBuf = match zip {
        Some(zip) => zip.to_owned(),
        None => {
            let zip = folder.join("thirdhand.zip");
            let options = ["-fsSL", "--proto", "=https", "--max-time", "300", "-o"].map(Path::new);
            run("/usr/bin/curl", &[&options[..], &[&zip, Path::new(NEWEST)]].concat())?;
            zip
        }
    };
    run("/usr/bin/ditto", &[Path::new("-x"), Path::new("-k"), &zip, &folder])?;
    let name = place::app();
    let name = name.file_name().ok_or("this app has no name")?;
    let next = exchange::newer(&folder.join(name), OWN)?;
    let done = with(&next, Want::Leave, &turn);
    let _ = std::fs::remove_dir_all(&folder);
    done
}

fn back() -> Said {
    let turn = exchange::turn()?;
    with(&exchange::before()?, Want::Back, &turn)
}

/// Exchanges it once the process that stays has left off, which it holds for as long as we are connected.
fn with(next: &Next, want: Want, turn: &exchange::Turn) -> Said {
    exchange::settle(next)?;
    // Going back is asked about, so then it has to run.
    let runs = if want == Want::Back { Some(socket::started()?) } else { socket::connect()? };
    if let Some(socket) = &runs {
        ask(want, socket)?;
    }
    exchange::exchange(next, OWN, Instant::now() + LEFT, turn)?;
    Ok(format!("thirdhand {} is here, and {OWN} is kept: `thirdhand back`", next.version))
}

fn ask(want: Want, socket: &UnixStream) -> Said {
    let mut to = socket;
    link::ask(want, &mut BufReader::new(socket), &mut to)
}
