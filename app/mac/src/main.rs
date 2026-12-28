//! thirdhand on the Mac. `thirdhand mcp` is what an agent starts; it joins the one process that stays, which launchd
//! starts from this same app.

#[cfg(target_os = "macos")]
mod allows;
#[cfg(target_os = "macos")]
mod asks;
#[cfg(target_os = "macos")]
mod callers;
#[cfg(target_os = "macos")]
mod changes;
#[cfg(target_os = "macos")]
mod opens;
#[cfg(target_os = "macos")]
mod screen;
#[cfg(target_os = "macos")]
mod stays;

const HELP: &str = "thirdhand: lets agents use this Mac's apps in the background, over MCP.

  thirdhand mcp       the MCP server, for an agent's MCP settings
  thirdhand status    whether it is stopped, and what macOS lets it use
  thirdhand stop      refuse everything until resumed (also ctrl+option+escape)
  thirdhand resume    asks you on screen first
  thirdhand quit
  thirdhand install   have macOS start it when it is needed
  thirdhand update    to the newest version, once nothing is being done
  thirdhand back      to the version before, if you say so on screen

  claude mcp add thirdhand -- /Applications/thirdhand.app/Contents/MacOS/thirdhand mcp";

fn main() {
    // The same program is also what shuts an open list if the one that stays dies.
    #[cfg(target_os = "macos")]
    if mac_hands::helper::served() {
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        #[cfg(target_os = "macos")]
        [] if opens::is_opened() => opens::opened(),
        [] | ["help" | "--help" | "-h"] => Ok(HELP.to_owned()),
        #[cfg(target_os = "macos")]
        ["serve"] => stays::serve(false),
        // For tests. There is none that says yes.
        #[cfg(target_os = "macos")]
        ["serve", "--refuse-all"] => stays::serve(true),
        #[cfg(target_os = "macos")]
        all => changes::change(all).or_else(|| asks::command(all)).unwrap_or_else(|| Err(HELP.to_owned())),
        #[cfg(not(target_os = "macos"))]
        _ => Err(HELP.to_owned()),
    };
    match done {
        Ok(text) if text.is_empty() => {}
        Ok(text) => println!("{text}"),
        Err(why) => {
            eprintln!("thirdhand: {why}");
            std::process::exit(1);
        }
    }
}
