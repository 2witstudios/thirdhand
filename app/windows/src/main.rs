//! thirdhand on Windows. `thirdhand mcp` is what an agent starts; it joins the one process that stays.

#[cfg(windows)]
mod stays;

const HELP: &str = "thirdhand: lets agents use this computer's apps in the background, over MCP.

  thirdhand mcp       the MCP server, for an agent's MCP settings
  thirdhand status    whether it is stopped
  thirdhand stop      refuse everything until resumed (also ctrl+alt+escape)
  thirdhand resume    asks you on screen first
  thirdhand quit
  thirdhand question-keys ctrl+shift+f11
                      the keys that lead to a question; Tab and Space then answer it

  claude mcp add thirdhand -- thirdhand.exe mcp";

/// Remembers other keys for getting to a question. They answer nothing by themselves.
#[cfg(windows)]
fn choose(keys: &str) -> Result<String, String> {
    let keys = windows_hands::question::Combination::read(keys)
        .ok_or("these can't be used. Try something like ctrl+shift+f9, and not ctrl with alt")?;
    let file = stays::kept("question-keys")?;
    let folder = file.parent().ok_or("no folder")?;
    let written = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&file, keys.name()));
    written.map_err(|e| e.to_string())?;
    Ok(format!("{} leads to a question from now on", keys.name()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        [] | ["help" | "--help" | "-h"] => Ok(HELP.to_owned()),
        #[cfg(windows)]
        ["serve"] => stays::serve(false, Box::new(server::Strangers)),
        // For tests. There is none that says yes.
        #[cfg(windows)]
        ["serve", "--refuse-all"] => stays::serve(true, Box::new(server::Strangers)),
        #[cfg(windows)]
        ["question-keys", keys] => choose(keys),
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
