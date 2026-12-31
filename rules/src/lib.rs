//! The rules of this repository that no ready-made tool checks. Each finding says where, what and why.
//!
//! Formatting and lints are `cargo fmt` and `cargo clippy`; licences and known vulnerabilities are
//! `cargo deny`; secrets are `gitleaks`. `check.sh` runs them all.

mod manifest;
mod people;
mod targets;

use std::fs;
use std::path::Path;
use std::process::Command;

pub use people::personal;

/// Lines in one source file.
pub const LONGEST_FILE: usize = 400;
/// Lines in the shared code: everything that ships, but for the parts that have a limit of their own.
/// It is what was left once a change had only taken code out, and 21 for going back: the question that names both versions,
/// and who is at the other end by a name that no other process can come to have. 19 more are for macOS 27.3, where the person
/// allows single apps: an agent waits while they do, and then the app and the rules are looked at again. And 18 for a step
/// that looks on while its page loads. 35 for a stop key that another program took: it is noticed while no agent is at
/// work, and said with the other way to stop. And 125 for the keyboard while something of ours has it: a key of the
/// person's that went there is told, stops the call and proves nothing, and a list that takes the keyboard from behind
/// waits for still hands. And 4 for a page that didn't hear that its field was left. 102 more for giving back: the call
/// ends if the front couldn't be, another window of the person's own app is given back by the window, an app that comes
/// late by our doing goes back, a list that comes late is closed or said to stay, and a question about a choice says of
/// which list. And 29 for a permit that says whose it is. 16 for a control that isn't used in front once another of its
/// name has come. And 10 for an answer that doesn't show a window that is gone as it is now. And 77 for an app that says
/// only in front where its cursor is: a key is judged there by that, and no key puts in text or takes some
/// out, nor is anything pasted, where nobody can tell. And 68 for a ref that isn't used for what is called something else
/// since that agent was told of it. And 8 for a key that may have gone to a window which came in front just then, and for
/// menu items that close one. 131 more for what may go to a window where the agent has used nothing yet, and for the question
/// before it saves what the person did there. And 25 for a list of ours whose options are loading still, which nothing
/// tells to be open: it is closed or told all the same, or would take the person's next key. And 212 for what the agent
/// chose: "Public" counts for the Save that commits it, however it was chosen and also in a later call. And 408 for a file
/// that is given to a website: the question shows its whole path and who asked for it before it goes, however it is opened,
/// and "always" is for one folder. In these are 85 for a wide rule that says it covers no file, and for what an agent
/// with only some websites is told of that window. And 5 for an app that we asked to come forward and that comes late: it
/// goes back though something was done in it since. And 102 for "Save" on a page, which is a kind of its own: whoever lets go
/// what isn't known is still asked about it, and what was said against that before holds for it too. And 250 for the rule
/// in which window of an app a key may go, and when into the address bar, which was in both platforms before. 13 for telling
/// a platform which keys and items act beside the cursor, and 6 for knowing Insert in every language of Edit. And 440 for the
/// choices in a page's dialog, which are asked about once, with the button that commits them: that they are named there with
/// their kinds, also for a file, that a page which keeps them by itself or a dialog that warns is asked about at once, and that a receipt says what
/// nobody was asked about. In these are 73 for one that would be lost on the way: by a double click that ends its dialog, by a stop, by a dialog that comes back, by a page that turns it, or
/// by a button that needs the front. And 4 for the reason why a cursor can't be told. And 32 for a question in our own window:
/// its client hears at once that it is there, and why it isn't in the chat, and what a client that isn't trusted says of the rules can make them stricter; one that doesn't read holds up nothing. And 1 for a new stop
/// that Windows didn't show to another copy. And 60 for a list that opens only after it was closed: it is closed again or told,
/// or would take the person's next key. And 72 for a window whose page is missing, which was told as if that were all
/// there is, and for a locked Mac: nobody is asked anything meanwhile. And 147 for a page that could be old: nothing is done in it, it isn't left or closed, nobody is asked, the agent
/// hears why, a minimised window costs the others nothing and is sent to the front only if the display is on, and what ends every window still counts it. And for such a page in an app that is no browser, where a key could go in unseen, and for a covered window, which costs the one in sight nothing. And 23 for a client that speaks for the person
/// and whose first call is here before that is known: until then its rules wouldn't all count. And 9 for what is selected in a list that a page
/// draws of options: a yes for one mail deleted another, and "OK" did what was selected unasked. And 45 for what a platform doesn't have used in the system's window for files: there a key,
/// a text or a menu renamed the person's file or put it into the Trash, on Windows. On a Mac none was seen to. And 18 for quitting in the middle
/// of a step: the front stayed with the app it was lent to, and the person's next keys went there. And 352 for a
/// question that stands at the person's phones and in the window at once, where the phone signs its answer: what both show,
/// whose question is open, a lock meanwhile, and that nobody is asked the same again and again. And 285 to connect a phone by its code and take it
/// off, and for "Never ask me" by hand at the computer. And 178 for a file on the clipboard, which
/// is pasted into a page only by a yes for that very paste: every way to paste is known for one, and what is there is compared
/// with what was asked right before and after. And 12 for the rows of a list that a system tells as options: in such a dialog
/// they wait for the button too. And 2 so that what an option of a list is called is said of no other control, unless it is ticked. And 73 for
/// questions that say what is done, and where: of the system's window for files not the person's files and the page behind, for every click on a row there, with the
/// window of a browser that the step is in and not the first one, and nothing of the browser's own tab that the window's name says already. And 4 so that a question names no other window where nothing tells which one a menu is for. And 5 so that an agent whose question gets an earlier answer hears that nobody was asked this time.
/// And 423 for choosing that file.
/// Most of it protects: which page asked for the window is known on both systems, no key goes into one that nobody has read,
/// its button is pressed only if the person wasn't there since, and an agent hears nothing of one that isn't its website's.
/// The rest is convenience: `choose` gives a file in one step instead of three and is the only one that can say that no
/// window came, and one question is enough to look through a person's folders.
/// And 17 so that a row is never called by what another website's frame in it says, one way for all systems.
/// And 36 so that a page may call itself something else while the person reads the question, and a tab is told without its memory on every
/// system: 13 of them keep out the browser's own shortcuts and menu items, a page that wasn't read whole, and a name that says whom something is for or what a sum is for.
/// And 9 so that an agent hears which browser to use instead of one whose pages are never told, and isn't sent to a new tab there.
/// And 20 so that a yes for once to a frame of another website shows that frame, and its question says how much it is for.
/// And 8 so that a click on what already was selected isn't confirmed by that: a page may never have heard it.
/// And 6 so that a file can be chosen for a page in sight while another window of that browser is covered, and 7 so that a question speaks of a
/// yes that lasts only where the person can give one.
/// And 130 for where a key landed: 95 for the sign of its own field or of a password field, 35 for a cursor that is in another field after it.
/// And 28 so that nothing goes on by what somebody said in the person's name once they may not any more. And 460 for one question about a page's button and its file, mostly so that the yes is for that very file, page and press; 129 of them keep a window that stays open from the agent, and close it without asking anybody.
/// A change that needs more finds something to take out first.
pub const MOST_SHIPPED: usize = 17_240;
/// Parts that are counted by themselves, the folders of each, and their limits. On Windows a platform's crate and its
/// app are one part; on the Mac the app has its own, with the crate it is made of. The hands went from 6,000 to 7,000 for
/// two things: the question answered without a mouse, and the person's click kept out of what just opened.
/// Windows' went to 6,500 when the tests under `app/windows/suite` were no longer counted, some 900 lines that
/// nobody gets. That left room for the mends of what was found wrong before the release, and 100 more were for what an agent
/// does in the app the person is using. Since then the limit is what is used, and it rises only for a measured reason named
/// in the PR. The last 176 are for the person's keyboard: 850 of the 1,001 keys they typed in another window of an app went
/// into the agent's. And 17 for a box that doesn't say whether it is on, and 4 for keys where nobody
/// can say what has the cursor. And 162 for a message box that comes while an app is told something: neither it nor the app's
/// window could be read, each look took 5 s, and nobody could press an answer. And 8 for a step refused for a key that never went astray.
/// And 207 for what the person chooses while an app
/// is lent the front: 13 of 408 clicks on the taskbar were undone, and their Windows key could do nothing, twice.
/// And 17 so that we don't ask for the front a second time over what they have just chosen.
/// And 35 for a click of theirs in the lent app that is heard only after the app came: it was undone. And 17 so that what was seen
/// in one lending is never noted in the next. And 26 so that a quick click is
/// waited for too, also behind a move that is stamped later than it, one that was heard already isn't, and their old window
/// isn't asked for again meanwhile. And 6 so that an app that came in time goes back however long that wait took, and to test the wait's end.
/// And 708 more keep an
/// agent's keys and menu commands out of a window that may be the person's: they deleted from the text they were writing.
/// And 35 for windows that a field brought up over the person's, where they stayed; 15 of them tell what rose from what the person moved.
/// And 144 to look whether the PC is locked, or shows a screen saver with a password or a screen of Windows' own, right before every step.
/// No answer in time counts as locked.
/// And 42 for Windows' own cryptography, which checks what a phone signed, and 68 to ask at phones beside the window: whether
/// the session is locked, and this computer's name. And 70 for the window in which the person picks their phone's code, and 257 for
/// the settings on this PC: phones, "Never ask me", the stop, and the icon beside the clock that opens them.
/// And 618 for a page that its browser isn't drawing, as with the display off. It was told as it had been, 60 of 60 times, and
/// an agent pressed what had become another button. It is looked at before each look, after it and right before each step, and counts
/// only once it has been drawn for 3 s, as on a Mac: 50 ms was too short for a busy one, 25 of 374 were old or wrong. Some of them wait until all
/// that happened to its window has been heard, which can take long on a busy computer.
/// And 19 so that a page which comes back in the same tab, as with Back, isn't taken for one that a link led to.
/// And 3 to say that a minimised app was put back on the person's screen, as the Mac does.
/// And 3 so that no other program can say in our name that all news of windows was heard.
/// And 84 more: Chrome names an open list as the window its page is drawn in, 192 of 194 times that a page was refused in ordinary use. Our
/// preview comes once as we begin, not twice, which kept a covered page busy. And a page that no window's walk took is said to be missing.
/// And 4 to say in the settings what the PC needs so that the person can answer from elsewhere, and what that costs.
const APART: [(&[&str], usize); 9] = [
    // What people run to have it on their PC. Each release has it as a file of its own, as the Mac's below.
    (&["app/windows/install.ps1"], 111),
    (&["crates/app-store/"], 8_012),
    // The fake desktop, for tests alone. `manifest` sees to it that nothing that ships uses it. 10 have the
    // agent use something before its first key, as the rule for keys wants. 10 tell whose a key was before its app ended. 9 are a window without its page and a locked computer. The last 9 have it withhold what is in a window for files.
    // 14 are a clipboard, on which something else can be copied at any moment. 1 is a browser whose pages are never told.
    // 48 are for that window with rows and with a button that has to be in front once: only here can every order of what the person does be tried. 39 are for a window that is brought to a file.
    (&["crates/hands/"], 2_679),
    (&["crates/xcode-build/"], 1_500),
    // Speaks with whoever calls and asks the person. The App Store tools use it without the engine.
    // 42 are for a client that has the question put in its chat and doesn't read: its call hears the person's stop all the same.
    // 44 tell a client that a question is over, and why, if no request of its waits to be told.
    // 161 are for a question that a phone answers with a signature: its bytes, and what counts as a yes.
    // 249 put that question to the phones and the window at once: the first answer that counts ends it in both places.
    // 29 let the program behind it answer methods of its own, which connect a phone.
    (&["crates/asking/"], 1_841),
    // The last 202 are for the windows for files: which of their parts are used, and which keys go there. A step could rename a file.
    // And 17 so that keys go into the field for the name of a file to save: it was never recognised, and Return after a name was refused.
    // 24 are for Firefox's pages, which aren't used: it doesn't say whether it is drawing them.
    // 35 so that the browsers stop drawing covered pages once thirdhand has ended, also after one that was ended by force.
    // 33 so that a key goes only if what it was judged for still has the cursor, also where an app draws its own fields. No answer in
    // time is a no. And 6 because what is general in three long files has one of its own.
    // 151 for a step that waits in a busy app while the person comes to another window of it: the app comes over theirs, late. An app
    // that asks something as a field is left isn't waited for, what it switched off meanwhile isn't pressed, and how the person laid
    // the windows by then stays so.
    // 10 for an option of a list that a page draws and keeps open: told as a row, it sent, left or deleted at Ask, and nobody was asked.
    // 4 to wait until a row that was just scrolled to is called by its own name, and not by that of the row in its place before.
    // And 11 tell which page asked for such a window, by the rule that both systems share now. 1 says that no other browser is named yet.
    // 121 to tell the agent of each key that the person typed into an app that was lent the front.
    // 12 so that a click of the person's that is just bringing an app forward isn't lost with the letters after it.
    // 679 so that a page of Chrome or Edge is told and used only while its browser draws it. 13 of those say that a page is still loading
    // also where another window of the browser has one, and 18 that a question which the browser doesn't answer is never taken for an answer.
    // 55 so that a button isn't pressed before the app has taken the text in the fields that we never entered or left: it saved the old one.
    // 8 of those are for a dialog that opened without taking the front: its buttons go on working while the person types.
    // 152 so that a page in a frame is told as its own website's also where the website around it has the browser keep quiet about the
    // frame, and one that can be written in as a whole is a page all the same.
    // 5 so that an agent in Firefox hears what to use instead, and one in a mail program with the same windows doesn't.
    // 15 so that no name in a question is clipped, and what the screen has no room for is not asked. 5 of them are for its width.
    // 7 so that a control that says it has the cursor is believed only if Windows names the same one: two can say it at once.
    // 33 so that the person and the agent hear of it if another app has the stop key, and which way to stop is left.
    // 40 so that fewer keys go to a window of theirs that comes just then, and the agent is told of one that does: 8 and 32.
    // 272 so that a key in a page is told to have landed, or that it may have gone into a password field, and a late one passes for nothing. 25 limit its time in front.
    // 717 so that PurePoint can ask in its chat here too: a pipe that both know, who joined it, its version, their own yes, and why not. 67 so that an older one is ended.
    (&["crates/windows/", "app/windows/"], 11_656),
    // The last 312 are 279 for a whole kind of control on web pages that a press did nothing to, and 33 for a stop key that
    // another program has. What can go is taken out next, and the limit is what is left. 21 are for the name that a person sees
    // beside a control which has none itself. 523 are for an app's own lists, which open from behind: SwiftUI on macOS 15 needed 180 to
    // 697 ms for one with the front lent, and 170 ms was all there was.
    // 172 are for what the person does as the app in front ends: their click is lost, or macOS itself brings another app.
    // 19 are for an app that keeps the window of a list that is shut: until it ended no list was opened in any app.
    // 4 are for a sheet, told once.
    // 252 more: 100 say that the Mac is locked, and nobody is asked about what nobody could do then. The others tell which window is used,
    // and a page that is missing for good.
    // Those for a page that the browser may not be drawing: whether its window can be seen, which engine it is, both again before a step, a
    // window taken out of the Dock for it, and since when it has been in sight: one that has just come back is as old.
    // 11 let go of an app's observer on the main thread, as macOS crashed otherwise.
    // 17 are for keyboards with other letters while cmd is held: cmd+K was judged, and the app heard cmd+V.
    // 74 are for a page that comes back by Back or Forward as the browser kept it. It is waited for, and one that comes by the agent's own
    // click isn't: one step has one page, and only if the person has touched nothing meanwhile.
    // 23 are for Finder: on macOS 15 nobody has the front once the person's app has ended, and none was lent then.
    // 40 say what sort of thing is on the clipboard, by the names of its kinds.
    // And 18 for ctrl, where an app can go by the Control character: ctrl+Y was Control-Z on a Polish one.
    // 40 are for a field and its label that tell no window, as "Save As:" does: without them nobody's agent can name a file.
    // 319 are for the system's windows for files: a text set as an agent's step sets one renamed the person's file (run 52485152516), and by
    // the code a key or a menu could too. So what is known goes there and nothing else, looked at right before each.
    // 29 look at what has the cursor before another field takes it: the name could be taken half written.
    // 618 are for choosing a file there. Nearly all protect: which file its button would open, that no key goes to a window that came
    // meanwhile, and which windows of an app the person used last. About 60 are convenience: a file is chosen in its rows from behind, so
    // the person isn't interrupted.
    // 55: a click doesn't take a name that is being written either ("Cancel" did in Safari on 26), and a part of such a window that can't
    // say what it is costs nobody the whole read.
    // 194 are for a frame that its page says is there for looks only: browsers then leave out whose it is, and what another website said was
    // told and used as the page's own.
    // 22 because two files are in two parts: they were longer than 400 lines.
    // And 1 for a tab that is told without its memory.
    // And 54 so that a long list is told as far as it was read: its windows say what they are before the rows out of view, but not while
    // the app has the front for us.
    // 33 are for Safari's own lists, which a click or a key opened over the person's work.
    // 13 are for a page that a browser was silent about: it is waited for once, and not twice. 12 say that an app may still save a field's old text. 147 bring a window for files to a file folder by folder, and look the file up before the person is asked; 51 went out of the shared code for it.
    (&["crates/mac/"], 10_057),
    // What people run to have the app on their Mac. Each release has it as a file of its own.
    (&["app/mac/install.sh"], 65),
    // Being an app on the Mac: launchd, who is calling, updating and going back. The last 64 say why PurePoint's daemon isn't
    // trusted: an old app is told from a stranger, and a stranger hears nothing of it. And 65 for its first call
    // after a restart that is here before its introduction, and an answer to each of those. And 28 so that nothing
    // from the job that builds takes the place of a script that runs with the certificate, and a version is one commit.
    (&["crates/mac-app/", "app/mac/"], 2_343),
];
/// Nothing of ours may be under these. The first asks nobody and knows no brief: whoever builds with it says what. The
/// second is what an app needs of macOS, and has lines of its own; if it knew the hands or the engine, those lines could
/// be used to get round the hands' limit.
const ALONE: [&str; 2] = ["crates/xcode-build/", MAC_APP];
const MAC_APP: &str = "crates/mac-app/";
/// The one place that may use it, and so the only one that knows both it and the hands.
const KNOWS_MAC_APP: &str = "app/mac/";
/// Direct dependencies of one crate.
pub const MOST_DEPENDENCIES: usize = 10;

/// The new code. The prototypes beside it are kept to be read, and go away.
const OURS: [&str; 4] = ["crates/", "app/", "rules/", "proof/"];
/// They call the system, which can't be done without `unsafe`.
const PLATFORMS: [&str; 3] = ["crates/mac/", "crates/mac-app/", "crates/windows/"];
const SOURCE: [&str; 5] = ["rs", "swift", "py", "sh", "ps1"];
/// Holds the names that `names` looks for.
const NAMES: &str = include_str!("../names.txt");

/// A text file: where it is, written with `/`, and what it says.
struct File {
    path: String,
    text: String,
}

/// What gives a control of another app the keyboard focus on Windows. All windows of an app share it, so it takes what the
/// person types in another one along. One file asks first whether they are there, and nothing else may do any of this.
const TAKES_FOCUS: [&str; 5] = ["SetFocus(", ".Select(1)", "BM_CLICK", "desk::click(", "SetActiveWindow("];
/// Pages ask for it themselves until they go through that file as well.
const GIVES_FOCUS: [&str; 2] = ["crates/windows/src/focus.rs", "crates/windows/src/pages.rs"];

fn focusing(f: &File) -> Vec<String> {
    if !f.path.starts_with("crates/windows/src/") || GIVES_FOCUS.contains(&f.path.as_str()) {
        return Vec::new();
    }
    // `SetAutoSetFocus(` is another word.
    let whole =
        |code: &str, w: &str, at: usize| w.starts_with('.') || !code[..at].ends_with(char::is_alphanumeric);
    let has = |code: &str, w: &str| code.match_indices(w).any(|(at, _)| whole(code, w, at));
    let hit = |line: &str| {
        let code = line.split("//").next().unwrap_or("");
        TAKES_FOCUS.into_iter().find(|w| has(code, w))
    };
    let hits = (1..).zip(f.text.lines()).filter_map(|(n, l): (usize, _)| Some((n, hit(l)?)));
    hits.map(|(n, w)| format!("{}:{n}: `{w}` can take the person's keyboard, and is for focus.rs", f.path))
        .collect()
}

/// Every rule that something under `root` breaks.
pub fn check(root: &Path) -> Vec<String> {
    let files = match files(root) {
        Ok(files) => files,
        Err(why) => return vec![format!("the files couldn't be listed: {why}")],
    };
    let mut found = Vec::new();
    let mut shipped = 0;
    let mut apart = [0; APART.len()];
    for f in &files {
        let lines = f.text.lines().count();
        let source = SOURCE.iter().any(|e| f.path.ends_with(&format!(".{e}")));
        let ours = OURS.iter().any(|o| f.path.starts_with(o));
        if ships(&f.path) && source {
            match APART.iter().position(|(folders, _)| folders.iter().any(|p| f.path.starts_with(p))) {
                Some(i) => apart[i] += lines,
                None => shipped += lines,
            }
        }
        if source && ours && lines > LONGEST_FILE {
            found.push(format!("{}: {lines} lines, and {LONGEST_FILE} is the most", f.path));
        }
        if f.path.starts_with("crates/engine/") {
            found.extend(names(f));
        }
        if f.path.ends_with(".rs") {
            found.extend(unsafety(f));
            found.extend(focusing(f));
        }
        if f.path.ends_with("Cargo.toml") && ours {
            found.extend(manifest::check(&f.path, &f.text));
        }
        found.extend(personal(&f.path, &f.text));
        found.extend(started(f));
    }
    found.extend(targets::check(&files));
    found.extend(watched(&files));
    if shipped > MOST_SHIPPED {
        found.push(format!("{shipped} shipped lines in the shared code, and {MOST_SHIPPED} is the most"));
    }
    for ((folders, most), lines) in APART.iter().zip(apart) {
        if lines > *most {
            let folders = folders.join(" and ");
            found.push(format!("{lines} shipped lines in {folders}, and {most} is the most"));
        }
    }
    found
}

/// What a hosted test waits for, one path on each line. One that is gone would keep it from running, and nobody would see.
const WATCHED: &str = "crates/mac/tests/mac/files.txt";

fn watched(files: &[File]) -> Vec<String> {
    let there =
        |path: &str| files.iter().any(|f| f.path == path || path.ends_with('/') && f.path.starts_with(path));
    let list = files.iter().find(|f| f.path == WATCHED).map_or("", |f| f.text.as_str());
    let gone = (1..).zip(list.lines()).filter(|(_, l)| !l.is_empty() && !l.starts_with('#') && !there(l));
    gone.map(|(n, path)| format!("{WATCHED}:{n}: {path} is no longer there")).collect()
}

/// The fake desktop is counted too, though nobody gets it, and has a limit of its own. An app's tests aren't, nor are
/// the scripts in its folder `suite`. Anything else there could be built into the program.
fn ships(path: &str) -> bool {
    let tests = path.contains("/tests/") || path.split('/').nth(2) == Some("suite") && path.ends_with(".py");
    path.starts_with("app/") && !tests || path.starts_with("crates/") && path.contains("/src/")
}

/// A tag has no paths, so it starts every workflow that names paths alone.
fn started(f: &File) -> Option<String> {
    let said = f.text.lines().filter(|l| !l.trim_start().starts_with('#'));
    let mut lines = said.skip_while(|l| !l.starts_with("  push:"));
    let push = lines.next()?.to_owned() + &lines.take_while(|l| l.starts_with("   ")).collect::<String>();
    let names = |what: &str| push.contains(what);
    let any =
        f.path.starts_with(".github/workflows/") && names("paths") && !names("branches:") && !names("tags:");
    any.then(|| format!("{}: every tag would start it, as it names paths and no branches", f.path))
}

/// What git tracks, and what it would if it were added. Going by a folder's name would let anything hide
/// in one called `build`.
fn files(root: &Path) -> Result<Vec<File>, String> {
    let list = ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--deduplicate"];
    let out = Command::new("git").arg("-C").arg(root).args(list).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    let paths = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut files = Vec::new();
    for path in paths.split('\0').filter(|p| !p.is_empty()) {
        // A link's own file is listed too, if it is in the repository.
        let whole = root.join(path);
        if whole.is_file()
            && !whole.is_symlink()
            && let Ok(text) = fs::read_to_string(&whole)
        {
            files.push(File { path: path.to_owned(), text });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// A platform or an app named in the engine, in code, words or a file's own name.
fn names(f: &File) -> Vec<String> {
    let banned: Vec<&str> = NAMES.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let is_banned = |word: &str| {
        banned.iter().any(|b| {
            if b.starts_with(char::is_uppercase) { word == *b } else { word.eq_ignore_ascii_case(b) }
        })
    };
    let lines = std::iter::once((0, f.path.as_str())).chain((1..).zip(f.text.lines()));
    let mut found = Vec::new();
    for (n, line) in lines {
        for word in line.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            if is_banned(word) || humps(word).iter().any(|w| is_banned(w)) {
                found.push(format!("{}:{n}: the engine names \"{word}\"", f.path));
            }
        }
    }
    found
}

/// The parts of a name such as `MacHands`.
fn humps(word: &str) -> Vec<&str> {
    let mut cuts: Vec<usize> =
        word.char_indices().filter(|(_, c)| c.is_uppercase()).map(|(i, _)| i).collect();
    cuts.push(word.len());
    let mut from = 0;
    let mut parts = Vec::new();
    for cut in cuts {
        parts.push(&word[from..cut]);
        from = cut;
    }
    parts
}

/// The compiler forbids it as well, but a crate could forget to ask.
fn unsafety(f: &File) -> Vec<String> {
    let shipped = f.path.starts_with("crates/") || f.path.starts_with("app/");
    if !shipped || PLATFORMS.iter().any(|p| f.path.starts_with(p)) {
        return Vec::new();
    }
    let code = |line: &str| line.split("//").next().unwrap_or("").to_owned();
    let named =
        |line: &str| code(line).split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "unsafe");
    let hits = (1..).zip(f.text.lines()).filter(|(_, l)| named(l));
    hits.map(|(n, _): (usize, _)| format!("{}:{n}: `unsafe` outside the platform crates", f.path)).collect()
}
