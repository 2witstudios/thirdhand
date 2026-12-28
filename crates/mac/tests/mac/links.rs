//! After a click on an ordinary link, is the new page there? If not: for how long, does the look say so, and what brings it back?
//! The page tells our server when it has loaded, so nothing here goes by what thirdhand reads.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;
use std::time::Duration;

use mac_hands::clock;
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFBoolean, CFRetained, CFString, CGSize};
use serde_json::json;

use super::old::{Rounds, out_of_sight, short, waits};
use super::{Heard, behind, call, pause, pid, state};

const ROUNDS: usize = 8;
/// Past the 10 s after which thirdhand stops saying that a page is still to come.
const WAITS: Duration = Duration::from_secs(12);
/// What may bring it back. Each round begins with another one.
const WAYS: [&str; 4] = [
    "asked for its pages again",
    "asked not to and then to",
    "the focus moved inside the app",
    "a small resize",
];

/// A page with one link to the next. Every other one is long, as a page as small as a test's may be a case of its own.
pub(crate) fn page(address: &str) -> String {
    let get = |key: &str| {
        let q = address.split_once('?').map_or("", |(_, q)| q);
        q.split('&').find_map(|p| p.strip_prefix(key)?.strip_prefix('=')).unwrap_or("0").to_owned()
    };
    let (who, n) = (get("who"), get("n").parse::<usize>().unwrap_or(0));
    let next = n + 1;
    let more: String = if n.is_multiple_of(2) {
        String::new()
    } else {
        (0..150)
            .map(|i| format!("<p>Line {i} of a page that is longer <a href=#{i}>part {i}</a></p>"))
            .collect()
    };
    format!(
        "<!doctype html><title>Link {n}</title><h1>At {n}</h1><a href=\"/link?who={who}&n={next}\">Onward {next}</a><input aria-label=Search>{more}\
         <script>addEventListener('load', () => fetch('/heard/{who}%20Link%20{n}%20' + document.visibilityState))</script>"
    )
}

fn set(el: &AXUIElement, name: &'static str, yes: bool) -> String {
    // SAFETY: a yes or no is what these names take.
    let error = unsafe { el.set_attribute_value(&CFString::from_static_str(name), CFBoolean::new(yes)) };
    format!("{name}={yes}: {error:?}")
}

/// Tries one way, and says what macOS answered.
fn tries(way: &str, run: u32) -> Vec<String> {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(run as i32) };
    let (manual, enhanced) = ("AXManualAccessibility", "AXEnhancedUserInterface");
    let windows = behind::list(&app, "AXWindows").unwrap_or_default();
    if way == WAYS[0] {
        return vec![set(&app, manual, true), set(&app, enhanced, true)];
    }
    if way == WAYS[1] {
        let mut said = vec![set(&app, manual, false), set(&app, enhanced, false)];
        pause(300);
        said.extend([set(&app, manual, true), set(&app, enhanced, true)]);
        return said;
    }
    if way == WAYS[2] {
        // To each thing right inside the window, and to the window itself.
        let inside = windows.iter().flat_map(|w| behind::list(w, "AXChildren").unwrap_or_default());
        return inside.chain(windows.iter().cloned()).map(|el| set(&el, "AXFocused", true)).collect();
    }
    let mut said = Vec::new();
    for by in [1.0, 0.0] {
        let mut size = CGSize { width: 560.0 + by, height: 480.0 };
        for window in &windows {
            // SAFETY: a size, with the kind that says so, for the name that takes one.
            let error = unsafe {
                let size: CFRetained<AXValue> =
                    AXValue::new(AXValueType::CGSize, NonNull::from(&mut size).cast()).unwrap();
                window.set_attribute_value(&CFString::from_static_str("AXSize"), &size)
            };
            said.push(format!("{error:?}"));
        }
        pause(200);
    }
    said
}

/// What macOS itself gives of the windows, so that nothing of thirdhand's is in between: the roles, some deep.
fn raw(run: u32) -> String {
    fn walk(el: &AXUIElement, deep: usize, out: &mut Vec<String>) {
        if deep > 9 || out.len() > 60 {
            return;
        }
        let role = behind::text(el, "AXRole").unwrap_or_else(|e| e);
        let inside = behind::list(el, "AXChildren");
        out.push(format!(
            "{deep}:{role}({})",
            inside.as_ref().map_or("?".to_owned(), |c| c.len().to_string())
        ));
        inside.unwrap_or_default().iter().for_each(|c| walk(c, deep + 1, out));
    }
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(run as i32) };
    let mut out = Vec::new();
    behind::list(&app, "AXWindows").unwrap_or_default().iter().for_each(|w| walk(w, 0, &mut out));
    out.join(" ")
}

struct Links<'a, 'b> {
    r: &'a mut Rounds<'b>,
    heard: &'a Heard,
    at: BTreeMap<String, usize>,
    counts: BTreeMap<String, usize>,
}

impl Links<'_, '_> {
    fn count(&mut self, what: String) {
        *self.counts.entry(what).or_default() += 1;
    }

    fn there(&self, app: &str, n: usize) -> (bool, bool, String) {
        let out = self.r.t.engine.look(&call(), Some(app), None, None);
        (out.text.contains(&format!("At {n}\"")), out.text.contains("still loading"), out.text)
    }

    /// Looks until the page is there, that long at most. How long it took.
    fn until(&self, app: &str, n: usize, most: Duration) -> Option<u128> {
        let from = clock::now();
        while clock::now().since(from) < most {
            if self.there(app, n).0 {
                return Some(clock::now().since(from).as_millis());
            }
            pause(250);
        }
        None
    }

    fn round(&mut self, what: &str, covered: bool, app: &str, run: u32, round: usize) {
        let who = short(app).to_owned();
        let n = self.at.get(&who).copied().unwrap_or(0) + 1;
        let name = format!("links, {what}, {app}");
        let from = self.heard.lock().unwrap().len();
        let sight = out_of_sight(run);
        let proven = !super::after::locked() && sight.is_ok() == covered;
        let name = if proven { name } else { format!("VOID, {sight:?}: {name}") };
        let step = json!([{"do": "click", "target": format!("Onward {n}")}]);
        let out = self.r.t.engine.act(&call(), app, &step);
        let loaded = waits(self.heard, from, &format!("{who} Link {n} "), 6000);
        let Some(loaded) = loaded else {
            println!("RESULT {name} {round}: the link led nowhere: {}", out.text.replace('\n', " / "));
            self.count(format!("{name}: the link led nowhere"));
            return self.anew(app, &who, from);
        };
        self.at.insert(who.clone(), n);
        let (first, said, text) = self.there(app, n);
        let took = self.until(app, n, WAITS);
        let size = if n.is_multiple_of(2) { "small" } else { "long" };
        println!(
            "RESULT {name} {round}, {size}: {loaded:?}, first look {first}, says that it loads {said}, there after {took:?} ms"
        );
        let Some(took) = took else {
            let (_, said, last) = self.there(app, n);
            println!(
                "       after 12 s it says that it loads {said}: {}",
                last.replace('\n', " / ").chars().take(500).collect::<String>()
            );
            println!("       raw: {}", raw(run));
            self.count(format!("{name}: MISSING for 12 s, says so in the end: {said}"));
            for i in 0..WAYS.len() {
                let way = WAYS[(i + round) % WAYS.len()];
                let answers = tries(way, run);
                let back = self.until(app, n, Duration::from_secs(5));
                println!("       {way}: {answers:?}: back after {back:?} ms");
                self.count(format!(
                    "{name}, tried: {way}: {}",
                    if back.is_some() { "BACK" } else { "not back" }
                ));
                if back.is_some() {
                    return;
                }
            }
            return self.anew(app, &who, self.heard.lock().unwrap().len());
        };
        if !first {
            println!(
                "       the first look: {}",
                text.replace('\n', " / ").chars().take(400).collect::<String>()
            );
        }
        let kind = if first { "there at the first look" } else { "there later" };
        self.count(format!("{name}: {kind}"));
        if !first && took > 1000 {
            self.count(format!("{name}: later than 1 s"));
        }
    }

    /// The app is ended and started on the first page. It gets the same place on the screen.
    fn anew(&mut self, app: &str, who: &str, from: usize) {
        println!("       {app} can't go on: {} ", state());
        let _ = (who, from);
        self.count(format!("{app}: given up"));
        self.at.insert(who.to_owned(), usize::MAX - 1);
    }
}

pub(crate) fn all(r: &mut Rounds<'_>, folder: &Path) {
    let heard = r.heard;
    let port = r.port;
    let address = |who: &str| format!("http://127.0.0.1:{port}/link?who={who}&n=0");
    let electron = std::env::var("ELECTRON").unwrap();
    let main = folder.join("electron");
    std::fs::create_dir_all(&main).unwrap();
    std::fs::write(main.join("package.json"), r#"{"name":"links","version":"1.0.0","main":"main.js"}"#)
        .unwrap();
    let code = "const {app, BrowserWindow} = require('electron'); app.whenReady().then(() => { const w = new BrowserWindow({width: 560, height: 480, show: false}); w.loadURL(process.argv.at(-1)).then(() => w.showInactive()); });";
    std::fs::write(main.join("main.js"), code).unwrap();
    let begin = |app: &str| {
        let mut open = Command::new("open");
        match app {
            "Electron" => open.args(["-g", "-a", &electron, "--args"]).arg(&main).arg(address("Electron")),
            "Safari" => open.args(["-g", "-a", "Safari", &address("Safari")]),
            _ => open.args(["-g", "-a", "Google Chrome", &address("Chrome")]),
        };
        assert!(open.status().unwrap().success());
    };
    let apps = ["Electron", "Google Chrome", "Safari"];
    apps.iter().for_each(|app| begin(app));
    pause(6000);
    let runs = apps.map(|app| (app, pid(app)));
    let mut l = Links { r, heard, at: BTreeMap::new(), counts: BTreeMap::new() };
    for (app, _) in &runs {
        println!(
            "       {app}: the first page is there after {:?} ms",
            l.until(app, 0, Duration::from_secs(20))
        );
    }
    for (what, covered) in [("in sight", false), ("covered", true)] {
        println!("\n==== links, {what}");
        for ((_, run), x) in runs.iter().zip([240.0, 0.0, 480.0]) {
            behind::place(*run, x);
        }
        if covered {
            super::old::cover(folder);
        }
        pause(3000);
        for round in 0..ROUNDS {
            for (app, run) in &runs {
                if l.at.get(short(app)).is_none_or(|n| *n < usize::MAX - 1) {
                    l.round(what, covered, app, *run, round);
                }
            }
        }
        super::old::uncover();
        // Whoever was given up begins anew.
        for (app, _) in &runs {
            if l.at.get(short(app)).is_some_and(|n| *n == usize::MAX - 1) {
                begin(app);
                l.at.remove(short(app));
                pause(4000);
            }
        }
    }
    println!("\n==== links, counted");
    for (what, n) in &l.counts {
        println!("RESULT count {n}x {what}");
    }
}
