//! `choose` with a whole path. The window has no field for one, so it is brought to the file from behind, after one question
//! for the page's button and the file.

use super::*;
use beside::{press, shows};
use objc2_core_graphics::CGEventFlags;

/// What the page tells of this file.
fn told(file: &Path) -> String {
    let size = std::fs::metadata(file).unwrap().len();
    format!("{} {size}", file.file_name().unwrap().to_string_lossy())
}

/// The same agent, asked about the page's button as well.
fn asks(t: &Try) -> Caller {
    let mut caller = t.caller.clone();
    caller.kept.retain(|rule| rule.id != "unclear");
    caller
}

fn does(t: &Try, person: &dyn engine::guard::Ask, over: &dyn Fn() -> bool, path: &Path) -> Outcome {
    let button = t.button();
    let from = clock::now();
    let call = Call { caller: asks(t), person, cancelled: over };
    let out = t.engine.act(&call, t.browser, &json!([{"do": "choose", "target": button, "text": path}]));
    println!("       choose: {:?}, lent {:?}, {:?}", clock::now().since(from), out.borrowed, out.receipts);
    out
}

fn gone(t: &Try) -> bool {
    t.until("whether a window for files is there", |v| Some(v.file_windows.is_empty()))
}

/// One step for a file that `path` leads to. Whether it went, and nothing else is as it shouldn't be.
fn goes(t: &mut Try, name: &str, path: &Path, comes: bool) {
    let real = path.canonicalize().unwrap();
    t.person.yes.store(true, Ordering::Relaxed);
    t.person.asked.lock().unwrap().clear();
    let out = does(t, &t.person, &|| false, path);
    let (came, asked) = (t.came(), t.person.asked.lock().unwrap().clone());
    let both = format!(", and give the website the file “{}”", real.display());
    let once = asked.len() == 1 && asked[0].starts_with("click “") && asked[0].contains(&both);
    let quiet = path == real || !out.text.contains(real.to_str().unwrap());
    let lent = out.borrowed.len() <= usize::from(t.browser == "Safari");
    let (went, shut) = (came == [told(&real)], gone(t));
    let ends = if comes {
        went && !out.failed
    } else {
        came.is_empty() && out.text.to_lowercase().contains("ask the person")
    };
    t.check(name, once && quiet && lent && ends && shut, &(&asked, &came, &out.borrowed, shut, &out.text));
    t.cancels();
}

/// Each way that a path can go, in one of the views.
pub(super) fn one_step(t: &mut Try, view: &str, at: &Path) {
    shows(view);
    *t.wants.lock().unwrap() = "";
    std::thread::park_timeout(Duration::from_secs(1));
    let name = |what: &str| format!("one step, view {view}: {what}");
    // Another one of that name nearer by, a folder called like a place, and a row far out of sight.
    let (twin, many) = (at.join("real/Downloads"), at.join("many"));
    for folder in [&twin, &many] {
        std::fs::create_dir_all(folder).unwrap();
    }
    std::fs::write(at.join("proof.txt"), "xx").unwrap();
    std::fs::write(twin.join("proof.txt"), "xxx").unwrap();
    (0..400).for_each(|n| std::fs::write(many.join(format!("made-up {n:03}.txt")), "xxxx").unwrap());
    let _ = std::os::unix::fs::symlink(at.join("real"), at.join("way"));
    goes(t, &name("three folders deep"), &at.join("real/proof.txt"), true);
    goes(t, &name("where it shows already"), &at.join("real/proof.txt"), true);
    goes(t, &name("a folder called like a place"), &twin.join("proof.txt"), true);
    goes(t, &name("back up, one of the same name"), &at.join("proof.txt"), true);
    goes(t, &name("the last of 400"), &many.join("made-up 399.txt"), true);
    goes(t, &name("through a link"), &at.join("way/proof.txt"), true);
    // The other rows know one file of that name.
    for folder in [&twin, &many] {
        let _ = std::fs::remove_dir_all(folder);
    }
    let _ = std::fs::remove_file(at.join("proof.txt"));
}

/// Icons say no file, and nothing in the sidebar leads to a hidden folder. The window is closed again, and the person has to choose.
pub(super) fn no_way(t: &mut Try, at: &Path) {
    shows("3");
    goes(t, "no way by icons", &at.join("real/proof.txt"), false);
    shows("1");
    let hidden = at.join(".hidden");
    std::fs::create_dir_all(&hidden).unwrap();
    std::fs::write(hidden.join("proof.txt"), "xxxxx").unwrap();
    goes(t, "no way to a hidden folder", &hidden.join("proof.txt"), false);
}

/// Says yes, and puts another file there first.
struct Swaps<'a>(&'a Path);

impl engine::guard::Ask for Swaps<'_> {
    fn ask(&self, _: &engine::guard::Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
        let other = self.0.with_extension("other");
        std::fs::write(&other, "y").unwrap();
        std::fs::rename(&other, self.0).unwrap();
        engine::guard::Said::Once
    }
}

pub(super) fn swapped(t: &mut Try, file: &Path) {
    let out = does(t, &Swaps(file), &|| false, file);
    let (came, shut) = (t.came(), gone(t));
    let right = came.is_empty() && shut && out.text.contains("has changed since the person was asked");
    t.check("another file in its place doesn't go", right, &(&came, shut, &out.text));
    t.cancels();
}

fn signal(run: i32, name: &str) {
    let _ = Command::new("kill").args([name, &run.to_string()]).status();
}

/// It was brought to a folder and stays open, as after a stop. What it shows there isn't told, also if the browser is late with an
/// answer, and after the person has it show another folder and in another view.
pub(super) fn kept_back(t: &mut Try, made: &str, file: &Path) {
    let run = i32::try_from(t.mac.find(t.browser).unwrap().run).unwrap();
    // The file isn't there, so nothing goes however long it takes.
    let none = file.with_file_name("not there.txt");
    let names = |v: &View| v.controls.iter().any(|c| c.label == made || c.label.starts_with("proof.txt"));
    let brought = [3_u64, 4, 6].iter().any(|seconds| {
        t.cancels();
        let ends = clock::now() + Duration::from_secs(*seconds);
        t.person.yes.store(true, Ordering::Relaxed);
        does(t, &t.person, &|| clock::now() > ends, &none);
        t.until("what it shows", |v| Some(!v.file_windows.is_empty() && names(v)))
    });
    t.check("a stop leaves the window at a folder on the way", brought, &());
    let look = |t: &Try| {
        let call = Call { caller: t.caller.clone(), person: &t.person, cancelled: &|| false };
        t.engine.look(&call, Some(t.browser), None, None).text
    };
    let hidden = |t: &mut Try, when: &str| {
        let said = look(t);
        let says = said.contains(made) || said.contains("proof.txt");
        t.check(&format!("nothing of it is told {when}"), !says, &said);
        said
    };
    let said = hidden(t, "at once");
    t.check("and that is said", said.contains("What the window for files shows isn't told"), &said);
    for (after, long) in [(0, 300), (30, 300), (80, 700), (0, 1_500), (150, 1_500), (0, 6_000), (60, 6_000)] {
        let stops = std::thread::spawn(move || {
            std::thread::park_timeout(Duration::from_millis(after));
            signal(run, "-STOP");
            std::thread::park_timeout(Duration::from_millis(long));
            signal(run, "-CONT");
        });
        let said = hidden(t, &format!("as it is silent for {long} ms after {after}"));
        stops.join().unwrap();
        println!(
            "       told of the window: {}, {} lines",
            said.contains("isn't told"),
            said.lines().count()
        );
        hidden(t, "once it answers again");
    }
    // Command-1 and Command-2, in front.
    for (key, view) in [(19, "a list"), (18, "columns")] {
        let _ = Command::new("open").args(["-a", t.browser]).status();
        std::thread::park_timeout(Duration::from_secs(1));
        press(key, CGEventFlags::MaskCommand);
        std::thread::park_timeout(Duration::from_secs(1));
        let _ = Command::new("open").arg(&t.theirs_at).status();
        std::thread::park_timeout(Duration::from_secs(1));
        let there = t.until("what it shows", |v| Some(names(v)));
        println!("       {view}: it shows one of the names: {there}");
        hidden(t, &format!("as {view}"));
    }
    // The one row without a name asks whether the agent may look, and then all of it is told.
    let row =
        look(t).lines().find_map(|l| Some(l.trim().strip_prefix('[')?.strip_suffix("] row")?.to_owned()));
    let (out, asked) = t.act(true, &json!({"do": "click", "target": row.clone().unwrap_or_default()}));
    let right = asked.len() == 1 && asked[0].starts_with("look through your files");
    t.check("the row without a name asks for a look", row.is_some() && right, &(&row, &asked, &out.text));
    let said = look(t);
    t.check("after a yes it is told", !said.contains("isn't told"), &said);
    t.cancels();
}
