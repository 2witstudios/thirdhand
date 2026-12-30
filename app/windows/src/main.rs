//! thirdhand on Windows. `thirdhand mcp` is what an agent starts; it joins the one process that stays.

#[cfg(windows)]
mod callers;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod stays;

const HELP: &str = "thirdhand: lets agents use this computer's apps in the background, over MCP.

  thirdhand mcp       the MCP server, for an agent's MCP settings
  thirdhand status    whether it is stopped
  thirdhand settings  phones that can answer for you, and “Never ask me”
  thirdhand stop      refuse everything until resumed (also ctrl+alt+escape, if `status` names no other way)
  thirdhand resume    asks you on screen first
  thirdhand quit

  claude mcp add thirdhand -- thirdhand.exe mcp";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        [] | ["help" | "--help" | "-h"] => Ok(HELP.to_owned()),
        #[cfg(windows)]
        ["serve"] => {
            let callers = callers::Callers::here();
            stays::host(false, Box::new(callers.clone())).and_then(|host| stays::serve(host, Some(callers)))
        }
        // For tests. There is none that says yes.
        #[cfg(windows)]
        ["serve", "--refuse-all"] => {
            stays::host(true, Box::new(server::Strangers)).and_then(|host| stays::serve(host, None))
        }
        #[cfg(windows)]
        [want] => stays::ask(want).unwrap_or_else(|| Err(HELP.to_owned())),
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
