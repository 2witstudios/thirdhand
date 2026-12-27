//! Does the exact part of an App Store submission from a written brief. An agent writes the brief and decides;
//! this checks it, tells Apple, reads it back and compares. It never makes up a value, and it doesn't submit.

pub mod apple;
pub mod bounds;
pub mod brief;
pub mod check;
pub mod fill;
pub mod look;
mod moment;
mod parts;
pub mod picture;
pub mod plan;
pub mod secrets;
mod shots;
pub mod trouble;
pub mod wire;

use std::cell::RefCell;
use std::path::Path;

use crate::apple::{APPLE, Apple, Pace};
use crate::brief::Brief;
use crate::look::Ready;
use crate::plan::Plan;
use crate::secrets::{Key, Secrets};
use crate::trouble::Trouble;
use crate::wire::{Curl, Wire};

/// What there is to do.
pub const USAGE: &str = "\
app-store check   <brief.toml>   what is missing or wrong in the brief and its files. Sends nothing
app-store compare <brief.toml>   what Apple has beside what the brief says. Changes nothing
app-store fill    <brief.toml>   writes what differs, then reads all of it back

Ends with 0: all as the brief says. 1: something differs, is missing or failed. 2: questions for the person,
nothing more was written. 3: nobody knows whether the last write arrived; run it again, it looks first.
4: only the person can go on.";

/// Everything outside: the variables, the connection, the clock.
pub struct Outside<'a> {
    /// Reads an environment variable.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// Carries requests. None is the system's `curl`.
    pub wire: Option<&'a dyn Wire>,
    /// How long to wait.
    pub pace: Pace,
}

impl std::fmt::Debug for Outside<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Outside")
    }
}

/// Runs one command. Everything it says goes through `out`, with every secret taken out.
pub fn run(args: &[String], outside: &Outside<'_>, out: &mut dyn FnMut(&str)) -> u8 {
    let secrets = RefCell::new(Secrets::default());
    let mut say = |text: &str| out(&secrets.borrow().hide(text));
    let [command, path] = args else {
        say(USAGE);
        return 2;
    };
    match command_of(command, Path::new(path), outside, &secrets, &mut say) {
        Ok(code) => code,
        Err(trouble) => {
            say(&trouble.to_string());
            match trouble {
                Trouble::Person(_) => 4,
                Trouble::Unknown(_) => 3,
                Trouble::OutOfBounds(_) => 2,
                Trouble::Refused(_) | Trouble::Failed(_) => 1,
            }
        }
    }
}

fn command_of(
    command: &str,
    path: &Path,
    outside: &Outside<'_>,
    secrets: &RefCell<Secrets>,
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    if !["check", "compare", "fill"].contains(&command) {
        say(USAGE);
        return Ok(2);
    }
    let text =
        std::fs::read_to_string(path).map_err(|e| Trouble::Failed(format!("{}: {e}", path.display())))?;
    let brief = match Brief::read(&text) {
        Ok(brief) => brief,
        Err(e) => return Ok(questions(&[e], say)),
    };
    let files = match check::check(&brief, path.parent().unwrap_or(Path::new("."))) {
        Ok(files) => files,
        Err(found) => return Ok(questions(&found, say)),
    };
    if command == "check" {
        say("The brief is complete. What Apple thinks of it: app-store compare");
        return Ok(0);
    }
    let secret = |name: &str| {
        let value = (outside.env)(name).filter(|v| !v.is_empty());
        let value =
            value.ok_or_else(|| Trouble::Person(format!("the secret {name} isn't in the environment")))?;
        secrets.borrow_mut().add(&value);
        Ok::<_, Trouble>(value)
    };
    let key = secret(&brief.access.key_secret)?;
    let key = Key::read(&key, &brief.access.key_id, brief.access.issuer_id.as_deref())
        .map_err(|e| Trouble::Person(format!("{}: {e}", brief.access.key_secret)))?;
    let demo = brief.review.as_ref().and_then(|r| r.demo_secrets.as_ref());
    let demo = demo.map(|d| Ok::<_, Trouble>((secret(&d.name)?, secret(&d.password)?))).transpose()?;
    let curl = Curl { keep_from: brief.secret_names() };
    let apple = Apple::new(outside.wire.unwrap_or(&curl), APPLE, key, outside.pace, secrets);
    let app = apple.open(&brief.app.bundle_id, brief.app.apple_id.as_deref())?;
    let ready = Ready { brief, files, demo };
    let plan = if command == "fill" {
        fill::fill(&apple, &app, &ready, say)?
    } else {
        look::look(&apple, &app, &ready)?
    };
    Ok(report(&plan, apple.writes(), say))
}

fn questions(found: &[String], say: &mut dyn FnMut(&str)) -> u8 {
    say(&format!("The brief leaves {} open. Ask the person; don't guess:", found.len()));
    found.iter().for_each(|q| say(&format!("ask     {q}")));
    2
}

fn report(plan: &Plan, writes: u32, say: &mut dyn FnMut(&str)) -> u8 {
    plan.same.iter().for_each(|s| say(&format!("same    {s}")));
    plan.writes.iter().flat_map(|w| &w.changes).for_each(|c| say(&format!("differs {c}")));
    plan.later.iter().for_each(|c| say(&format!("then    {c}")));
    plan.waiting.iter().for_each(|w| say(&format!("waiting {}", w.what)));
    plan.questions.iter().for_each(|q| say(&format!("ask     {q}")));
    let changed = if writes == 0 { "Nothing was changed.".to_owned() } else { format!("{writes} writes.") };
    if plan.done() {
        say(&format!(
            "All {} as the brief says, read back from Apple. {changed} Not submitted.",
            plan.same.len()
        ));
        return 0;
    }
    say(&format!(
        "Not finished: {} differ, {} come after that, {} to wait for, {} to ask. {changed}",
        plan.writes.len(),
        plan.later.len(),
        plan.waiting.len(),
        plan.questions.len()
    ));
    if plan.questions.is_empty() { 1 } else { 2 }
}
