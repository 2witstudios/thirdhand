//! The rules of the page of permissions, version 6, written down from its text alone, by somebody who hadn't read what
//! judges them now. Each part has its sentence. Where the page can be read in two ways, `Open` has the two.

use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Says {
    Allow,
    Ask,
    Never,
}
use Says::{Allow, Ask, Never};

/// Which way what the page leaves open is read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Open {
    /// "`*.example.com` for those under it": as close as the host itself, or further away.
    pub(crate) under_as_close: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Line {
    pub(crate) what: Option<&'static str>,
    pub(crate) app: Option<&'static str>,
    pub(crate) site: Option<&'static str>,
    pub(crate) control: Option<&'static str>,
    pub(crate) says: Option<Says>,
    pub(crate) over: bool,
    pub(crate) once: bool,
}

impl Line {
    pub(crate) fn json(&self, id: &str) -> Value {
        let says = match self.says.unwrap() {
            Allow => "allow",
            Ask => "ask",
            Never => "never",
        };
        let mut rule = json!({"id": id, "answer": says});
        for (key, value) in
            [("what", self.what), ("app", self.app), ("site", self.site), ("control", self.control)]
        {
            if let Some(value) = value {
                rule[key] = json!(value);
            }
        }
        if self.over {
            // The clock of the desktop that isn't real begins here.
            rule["until"] = json!("1970-01-01T00:00:00Z");
        }
        if self.once {
            rule["times"] = json!(1);
        }
        rule
    }
}

/// Where a step is: a website by host and port, or a page whose website can't be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Host(&'static str, u16),
    Untold,
}

pub(crate) struct Step {
    pub(crate) app: &'static str,
    /// The frame's and the page's around it: "acting in it needs both".
    pub(crate) pages: Vec<Page>,
    pub(crate) whats: Vec<&'static str>,
    /// Every button it reaches, by its name.
    pub(crate) buttons: Vec<&'static str>,
}

pub(crate) struct Layer {
    pub(crate) full: bool,
    pub(crate) lines: Vec<Line>,
}

/// How a line is about a website.
#[derive(PartialEq, Eq, Clone, Copy)]
enum Fit {
    /// The place itself.
    Own,
    /// Those under a host.
    Under,
    /// "There it only adds to what `*` says and never softens it."
    Adds,
    /// `*`
    Every,
}

fn fit(site: &str, page: Page, says: Says) -> Option<Fit> {
    if site == "*" {
        return Some(Fit::Every);
    }
    let Page::Host(host, port) = page else {
        // "The strictest rule about any site counts for it too."
        return (says != Allow).then_some(Fit::Adds);
    };
    let (name, at) = match site.rsplit_once(':') {
        Some((name, at)) => (name, Some(at.parse::<u16>().unwrap())),
        None => (site, None),
    };
    let under = name.strip_prefix("*.");
    let same = match under {
        // "for those under it"
        Some(over) => host.strip_suffix(over).is_some_and(|h| h.ends_with('.')),
        None => host == name,
    };
    let own = if under.is_some() { Fit::Under } else { Fit::Own };
    match at {
        _ if !same => None,
        // "With a port, any answer holds on that port alone, encrypted or not."
        Some(at) => (at == port).then_some(own),
        // "An allow holds only on https and its usual port; a never or ask holds on every port."
        None if port == 443 => Some(own),
        None => (says != Allow).then_some(Fit::Adds),
    }
}

/// The strictest of those nearest, and what only adds.
fn nearest(found: &[(u8, Says)], adds: &[Says], level: Says) -> Says {
    let near = found.iter().map(|f| f.0).min();
    let of = found.iter().filter(|f| Some(f.0) == near).map(|f| f.1).max().unwrap_or(level);
    adds.iter().copied().fold(of, Says::max)
}

fn site_answer(layer: &Layer, page: Page, what: Option<&str>, open: Open) -> Says {
    let (mut found, mut adds) = (Vec::new(), Vec::new());
    for line in live(&layer.lines).filter(|l| l.control.is_none() && l.what == what && l.app.is_none()) {
        let says = line.says.unwrap();
        match line.site {
            None => found.push((3, says)),
            Some(site) => match fit(site, page, says) {
                Some(Fit::Own) => found.push((0, says)),
                Some(Fit::Under) => found.push((u8::from(!open.under_as_close), says)),
                Some(Fit::Every) => found.push((2, says)),
                Some(Fit::Adds) => adds.push(says),
                None => {}
            },
        }
    }
    nearest(&found, &adds, level(layer, what))
}

fn app_answer(layer: &Layer, app: &str, what: Option<&str>, only_apps: bool) -> Option<Says> {
    let mut found = Vec::new();
    for line in live(&layer.lines).filter(|l| l.control.is_none() && l.what == what && l.site.is_none()) {
        match line.app {
            // "But for an app's ID, where capitals don't matter."
            Some(a) if a.eq_ignore_ascii_case(app) => found.push((0, line.says.unwrap())),
            Some("*") => found.push((2, line.says.unwrap())),
            None => found.push((3, line.says.unwrap())),
            Some(_) => {}
        }
    }
    if only_apps && found.iter().all(|f| f.0 == 3) {
        return None;
    }
    Some(nearest(&found, &[], level(layer, what)))
}

fn live(lines: &[Line]) -> impl Iterator<Item = &Line> {
    lines.iter().filter(|l| !l.over)
}

/// The table at the top of the page.
fn level(layer: &Layer, what: Option<&str>) -> Says {
    match what {
        Some("see" | "change" | "front") => Allow,
        Some("sign_in") => Ask,
        _ if layer.full => Allow,
        _ => Ask,
    }
}

/// What a button's lines say of it on this page, or in the app: of those on the place itself, else of those on `*`, which is
/// "for every site without a rule of its own". The page doesn't say that this holds for buttons too; the contract does
/// ("the closest rule counts"), so a button's "ask" on a website wins over its "never" on every website.
fn button(layer: &Layer, step: &Step, page: Option<Page>, what: &str) -> Option<Says> {
    let (mut found, mut adds) = (Vec::new(), Vec::new());
    for line in live(&layer.lines)
        .filter(|l| l.control.is_some_and(|c| step.buttons.iter().any(|b| b.eq_ignore_ascii_case(c.trim()))))
        .filter(|l| l.what.is_none_or(|w| w == what))
    {
        let says = line.says.unwrap();
        match (line.app, line.site, page) {
            (Some("*"), _, None) => found.push((2, says)),
            (Some(app), _, None) if app.eq_ignore_ascii_case(step.app) => found.push((0, says)),
            (_, Some(site), Some(page)) => match fit(site, page, says) {
                Some(Fit::Every) => found.push((2, says)),
                Some(Fit::Adds) => adds.push(says),
                Some(_) => found.push((0, says)),
                None => {}
            },
            _ => {}
        }
    }
    (!found.is_empty() || !adds.is_empty()).then(|| nearest(&found, &adds, Allow))
}

/// One question of the many that a step needs an answer to.
#[derive(Clone, Copy)]
enum Of<'a> {
    App(Option<&'a str>),
    Site(Page, Option<&'a str>),
}

/// "A yes turns an ask into allow", and which of the kept lines do that here.
fn covered(kept: &[Line], step: &Step, of: Of<'_>) -> bool {
    live(kept).filter(|l| l.control.is_none()).any(|l| match of {
        Of::App(what) => {
            l.what == what
                && l.site.is_none()
                && (l.app.is_some() || what.is_some())
                && l.app.is_none_or(|a| a == "*" || a.eq_ignore_ascii_case(step.app))
        }
        Of::Site(page, what) => {
            l.what == what
                && l.app.is_none()
                && (l.site.is_some() || what.is_some())
                && l.site.is_none_or(|s| fit(s, page, Allow).is_some())
        }
    })
}

/// What the page says of a step.
pub(crate) fn answer(layers: &[Layer], kept: &[Line], step: &Step, open: Open) -> Says {
    let mut all = Vec::new();
    let mut put = |of: Of<'_>, each: Vec<Says>| {
        // "The strictest counts." "If that is ask and a rule in kept covers it, it is allow." "A never stays never."
        let says = each.into_iter().max().unwrap_or(Allow);
        all.push(if says == Ask && covered(kept, step, of) { Allow } else { says });
    };
    // "Where and what are answered separately, and the stricter one counts."
    put(Of::App(None), layers.iter().map(|l| app_answer(l, step.app, None, false).unwrap()).collect());
    for page in &step.pages {
        put(Of::Site(*page, None), layers.iter().map(|l| site_answer(l, *page, None, open)).collect());
    }
    // "A step that does several things needs all of them", and nothing is used that may not be read.
    for what in step.whats.iter().copied().chain(["see"]) {
        let with = |layer: &Layer, page: Option<Page>, own: Option<Says>| {
            // "One button in a place" is about using it, and it only adds.
            let button = button(layer, step, page, what).filter(|_| what != "see");
            own.max(button)
        };
        // On a website the app is asked for itself, and only what is said of apps answers for it.
        let on_site = !step.pages.is_empty();
        let app = |l: &Layer| with(l, None, app_answer(l, step.app, Some(what), on_site));
        put(Of::App(Some(what)), layers.iter().filter_map(app).collect());
        for page in &step.pages {
            let site = |l: &Layer| with(l, Some(*page), Some(site_answer(l, *page, Some(what), open)));
            put(Of::Site(*page, Some(what)), layers.iter().filter_map(site).collect());
        }
    }
    all.into_iter().max().unwrap()
}
