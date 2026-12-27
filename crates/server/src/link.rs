//! The link between the process an agent starts and the one that stays. Both ends are here; the bytes
//! in between are the platform's, a pipe or a socket.
//!
//! Lines of JSON, as in MCP. The first says what is wanted, and is answered before anything else:
//!
//! ```text
//! → {"thirdhand":1,"want":"mcp"}          ← {"ok":true,"text":""}      and from then on MCP
//! → {"thirdhand":1,"want":"stop"}         ← {"ok":true,"text":"stopped"}    and that is all
//! ```

use std::io::{self, BufRead, BufReader, Read, Write};

use asking::{line, say};
use serde_json::{Value, json};

/// Both ends have to speak the same. Raised when the first line changes its meaning.
const VERSION: u64 = 1;

/// What the process that stays is wanted for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// To serve an agent.
    Mcp,
    /// To say whether it is stopped.
    Status,
    /// To say which version it is.
    Version,
    /// To do nothing more for any agent.
    Stop,
    /// To go on, if the person says so.
    Resume,
    /// To be exchanged for another version: to begin nothing new once nothing is being done any more. That holds for as
    /// long as whoever wanted it keeps the connection, so if they come to grief everything goes on. What had just ended
    /// may still be on its way to its agent, so the platform serves each connection to its end before the process ends.
    Leave,
    /// To end.
    Quit,
}

impl Want {
    const ALL: [(Want, &'static str); 7] = [
        (Want::Mcp, "mcp"),
        (Want::Status, "status"),
        (Want::Version, "version"),
        (Want::Stop, "stop"),
        (Want::Resume, "resume"),
        (Want::Leave, "leave"),
        (Want::Quit, "quit"),
    ];

    /// By the word for it, which is also the command a person types.
    pub fn named(word: &str) -> Option<Want> {
        Want::ALL.iter().find(|(_, w)| *w == word).map(|(want, _)| *want)
    }

    fn word(self) -> &'static str {
        Want::ALL.iter().find(|(want, _)| *want == self).map_or("", |(_, w)| w)
    }
}

/// What the other end wants, from its first line.
pub(crate) fn wanted(line: &[u8]) -> Result<Want, &'static str> {
    let hello: Value = serde_json::from_slice(line).unwrap_or_default();
    if hello["thirdhand"] != VERSION {
        return Err("another version of thirdhand is running; end it with `thirdhand quit` and try again");
    }
    hello["want"].as_str().and_then(Want::named).ok_or("thirdhand doesn't know that command")
}

pub(crate) fn answer(to: &mut impl Write, result: Result<&str, &str>) -> io::Result<()> {
    let (ok, text) = result.map_or_else(|e| (false, e), |t| (true, t));
    say(to, &json!({"ok": ok, "text": text}))
}

/// Says what is wanted and gives the answer. An error is one for the person to read.
pub fn ask(want: Want, from: &mut impl BufRead, to: &mut impl Write) -> Result<String, String> {
    let gone = "thirdhand's background process went away";
    say(to, &json!({"thirdhand": VERSION, "want": want.word()})).map_err(|_| gone)?;
    let answer: Value = line(from).and_then(|l| serde_json::from_slice(&l).ok()).ok_or(gone)?;
    let text = answer["text"].as_str().unwrap_or_default().to_owned();
    if answer["ok"] == true { Ok(text) } else { Err(text) }
}

/// Joins an agent to the process that stays, until either of them is gone. The caller then ends its
/// own process: that closes the link, which is how the other side learns that nobody is asking any more.
pub fn relay(
    agent: (impl Read + Send + 'static, impl Write + Send + 'static),
    host: (impl Read + Send + 'static, impl Write + Send + 'static),
) -> Result<(), String> {
    let ((asks, mut hears), (from_host, mut to_host)) = (agent, host);
    let mut from_host = BufReader::new(from_host);
    ask(Want::Mcp, &mut from_host, &mut to_host)?;
    let (over, is_over) = std::sync::mpsc::channel();
    let other = over.clone();
    std::thread::spawn(move || {
        pass(BufReader::new(asks), &mut to_host);
        let _ = over.send(());
    });
    std::thread::spawn(move || {
        pass(from_host, &mut hears);
        let _ = other.send(());
    });
    let _ = is_over.recv();
    Ok(())
}

fn pass(mut from: impl BufRead, to: &mut impl Write) {
    loop {
        let n = match from.fill_buf() {
            Ok([]) => return,
            Ok(bytes) => {
                if to.write_all(bytes).and_then(|()| to.flush()).is_err() {
                    return;
                }
                bytes.len()
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => 0,
            Err(_) => return,
        };
        from.consume(n);
    }
}
