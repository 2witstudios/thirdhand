//! Does the exact part of an App Store submission from a written brief. An agent writes the brief and decides;
//! this checks it, tells Apple, reads it back and compares. It never makes up a value.

pub mod apple;
mod ask;
pub mod asked;
pub mod bounds;
pub mod brief;
pub mod check;
mod command;
mod declare;
pub mod fill;
mod groups;
pub mod kept;
pub mod lists;
mod live;
pub mod look;
pub mod mcp;
pub mod moment;
mod own;
mod parts;
pub mod person;
mod phrase;
pub mod picture;
mod place;
pub mod plan;
pub mod privacy;
pub mod project;
mod record;
pub mod secrets;
mod shop;
mod shots;
mod stand;
mod status;
mod stood;
mod submit;
mod told;
mod upload;
mod whole;
pub mod wire;
mod words;

pub use command::command;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use xcode_build::build;
pub use xcode_build::{programs, trouble};

use crate::apple::{APPLE, Apple, Pace};
use crate::brief::Brief;
use crate::check::Files;
use crate::look::Ready;
use crate::person::{Person, Yes};
use crate::plan::Plan;
use crate::programs::Programs;
use crate::project::{Place, wanted};
use crate::secrets::{Key, Secrets};
use crate::trouble::Trouble;
use crate::wire::{Curl, Wire};
use crate::words::Quotes;

/// What there is to do.
pub const USAGE: &str = "\
app-store check   <brief.toml>   what is missing or wrong in the brief and its files. Sends nothing
app-store compare <brief.toml>   what Apple has beside what the brief says. Changes nothing
app-store fill    <brief.toml>   writes what differs, then reads all of it back
app-store store   <brief.toml>   names each change of price, countries and content rights, with a code for them.
                                 Changes nothing. With that code after it, makes exactly these changes
app-store build   <brief.toml>   archives and exports the app with Xcode, on a Mac. Uploads nothing
app-store upload  <brief.toml>   uploads what build made, unless Apple has it, and waits until it is processed
app-store submit  <brief.toml>   compares all of it and names what would be submitted, with a code for it. Changes
                                 nothing. With that code after it, submits it for review, once
app-store declare <brief.toml>   names each App Privacy answer, with a code for them. With that code after it, writes down
                                 the person's yes. Tells Apple nothing: the answers are entered on the website
app-store declared <brief.toml> <file>   compares the text of the App Privacy page with what was agreed to. Ends with 1
                                 when it can be published, and with 0 when it is
app-store status  <brief.toml>   Apple's status of the version, in one line. Changes nothing. Ends with 0 when nobody
                                 has to do anything, 4 when somebody has, 3 when Apple couldn't be read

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
    /// This moment, in seconds since 1970.
    pub now: &'a dyn Fn() -> u64,
    /// Who asks the person. None is the command line, where whoever types is taken for them: `store` and `submit`
    /// want a code there, and nothing asks.
    pub person: Option<&'a dyn Person>,
    /// More that may never be shown than what the brief names.
    pub hidden: Secrets,
    /// The programs it starts.
    pub programs: Programs,
    /// The folder for what it replaces, and for copies of what it sends. Only this tool uses it: never one that the brief names.
    pub keeps: Option<PathBuf>,
    /// The text of a page, for `declared`. None on the command line, which names a file.
    pub page: Option<String>,
}

impl std::fmt::Debug for Outside<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Outside")
    }
}

/// Runs one command. Everything it says goes through `out`, with every secret taken out.
pub fn run(args: &[String], outside: &Outside<'_>, out: &mut dyn FnMut(&str)) -> u8 {
    let secrets = RefCell::new(outside.hidden.clone());
    let mut say = |text: &str| out(&secrets.borrow().hide(text));
    let (command, path, code) = match args {
        [command, path] => (command, path, None),
        [command, path, code]
            if outside.person.is_none()
                && ["store", "submit", "declare", "declared"].contains(&command.as_str()) =>
        {
            (command, path, Some(code.as_str()))
        }
        _ => {
            say(USAGE);
            return 2;
        }
    };
    match command_of(command, code, Path::new(path), outside, &secrets, &mut say) {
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
    code: Option<&str>,
    path: &Path,
    outside: &Outside<'_>,
    secrets: &RefCell<Secrets>,
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    let known =
        ["check", "compare", "fill", "build", "upload", "store", "submit", "status", "declare", "declared"];
    if !known.contains(&command) {
        say(USAGE);
        return Ok(2);
    }
    let text =
        std::fs::read_to_string(path).map_err(|e| Trouble::Failed(format!("{}: {e}", path.display())))?;
    let brief = match Brief::read(&text) {
        Ok(brief) => brief,
        Err(e) => return Ok(questions(&[e], say)),
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    let yes = outside.person.map_or(Yes::Code(code), Yes::Person);
    // These need nothing of the store page.
    let making = ["build", "upload", "status", "declare", "declared"].contains(&command);
    let files = match if making { Ok(Files::new()) } else { check::check(&brief, dir) } {
        Ok(files) => files,
        Err(found) => return Ok(questions(&found, say)),
    };
    if command == "check" {
        say("The brief is complete. What Apple thinks of it: app-store compare");
        return Ok(0);
    }
    let answers = match making && command.starts_with("declare") {
        true => match declare::answers(&brief) {
            Ok(answers) => answers,
            Err(found) => return Ok(questions(&found, say)),
        },
        false => privacy::Answers::new(),
    };
    if command == "declared" {
        let page = match (&outside.page, code) {
            (Some(page), _) => page.clone(),
            (None, Some(file)) => {
                std::fs::read_to_string(file).map_err(|e| Trouble::Failed(format!("{file}: {e}")))?
            }
            (None, None) => {
                return Ok(questions(&["the text of the App Privacy page is missing".to_owned()], say));
            }
        };
        let own = (outside.keeps.as_deref(), (outside.now)());
        return declare::declared(&brief, &answers, &page, own, say);
    }
    let secret = |name: &str| {
        let value = (outside.env)(name).filter(|v| !v.is_empty());
        let value = value.ok_or_else(|| {
            Trouble::Person(match outside.person {
                Some(_) => {
                    format!("the secret {name} didn't come over the pipe that this tool was started with")
                }
                None => format!("the secret {name} isn't in the environment"),
            })
        })?;
        secrets.borrow_mut().add(&value);
        Ok::<_, Trouble>(value)
    };
    // Its text, for Xcode, and what signs with it.
    let key = || {
        let text = secret(&brief.access.key_secret)?;
        let key = Key::read(&text, &brief.access.key_id, brief.access.issuer_id.as_deref())
            .map_err(|e| Trouble::Person(format!("{}: {e}", brief.access.key_secret)))?;
        Ok::<_, Trouble>((text, key))
    };
    let curl = Curl { programs: outside.programs.clone(), keeps: outside.keeps.clone() };
    let wire = outside.wire.unwrap_or(&curl);
    if command == "build" {
        let project = match project::check(&brief, dir) {
            Ok(project) => project,
            Err(found) => return Ok(questions(&found, say)),
        };
        if let Some(person) = outside.person {
            // What the app is called, Apple says and not the brief.
            let apple = Apple::new(wire, APPLE, key()?.1, outside.pace, secrets);
            let app = apple.find(&brief.app.bundle_id)?;
            let quotes = Quotes::of(&secrets.borrow());
            person.agrees(&person::build(app.as_ref(), &brief, &project, &quotes)?)?;
        }
        let key = (project.signing == "cloud").then(key).transpose()?.map(|k| k.0);
        let key = key.as_deref().map(|text| build::Key {
            text,
            id: &brief.access.key_id,
            issuer: brief.access.issuer_id.as_deref().unwrap_or_default(),
        });
        build::build(&wanted(&brief), &project, dir, (key, &outside.programs), say)?;
        return Ok(0);
    }
    let open = if command == "upload" { project::numbers(&brief) } else { Vec::new() };
    if !open.is_empty() {
        return Ok(questions(&open, say));
    }
    let key = key()?.1;
    let review = brief.review.as_ref().filter(|_| !making);
    let demo = review.and_then(|r| r.demo_secrets.as_ref());
    let demo = demo.map(|d| Ok::<_, Trouble>((secret(&d.name)?, secret(&d.password)?))).transpose()?;
    let apple = Apple::new(wire, APPLE, key, outside.pace, secrets);
    if command == "status" {
        return Ok(status::status(&apple, &brief.app.bundle_id, brief.app.apple_id.as_deref(), &brief, say));
    }
    let app = apple.open(&brief.app.bundle_id, brief.app.apple_id.as_deref())?;
    if command == "declare" {
        let own = (yes, outside.keeps.as_deref(), (outside.now)());
        return declare::declare(&app, &brief, &answers, own, &apple.quotes(), say);
    }
    if command == "upload" {
        upload::upload(
            &apple,
            &app,
            &brief,
            Place::of(&wanted(&brief), dir).package(&wanted(&brief)).map(own::shown),
            (yes, outside.keeps.as_deref()),
            say,
        )?;
        return Ok(0);
    }
    if command == "store" {
        let (plan, last) = shop::store(&apple, &app, &brief, yes, say)?;
        let ends = report(&plan, apple.writes(), say);
        if !last.is_empty() {
            say(&last);
        }
        return Ok(ends);
    }
    let ready = Ready { brief, files, demo, locked: command == "submit", source: (path.to_owned(), text) };
    if command == "submit" {
        return submit::submit(&apple, &app, &ready, &ready.source.1, yes, (outside.now)(), say);
    }
    let mut shop = shop::look(&apple, &app, &ready.brief)?;
    let mut plan = if command == "compare" || !shop.questions.is_empty() {
        look::look(&apple, &app, &ready)?
    } else {
        fill::fill(&apple, &app, &ready, (yes, outside.keeps.as_deref(), (outside.now)()), say)?
    };
    // What was just filled in can be what kept a country closed, such as the age rating.
    if !shop.waiting.is_empty() && apple.writes() > 0 {
        shop = shop::look(&apple, &app, &ready.brief)?;
    }
    plan.take_store(shop);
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
    plan.store.iter().for_each(|c| say(&format!("store   {c}")));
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
        "Not finished: {} differ, {} come after that, {} for app-store store, {} to wait for, {} to ask. {changed}",
        plan.writes.len(),
        plan.later.len(),
        plan.store.len(),
        plan.waiting.len(),
        plan.questions.len()
    ));
    if plan.questions.is_empty() { 1 } else { 2 }
}
