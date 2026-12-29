//! What every platform has to do alike. One set of tests; each platform runs [`ALL`] on its own
//! [`Stage`], the fake one included.
//!
//! The stage shows one form, "Contract", in its own toolkit:
//!
//! | Control | When it is told |
//! |---|---|
//! | field "Name", empty | writes down `Name=…` |
//! | checkbox "News", off | `News=on` or `News=off` |
//! | pop-up "Plan": Free, Team | `Plan=…` |
//! | slider "Volume", 0 to 100, at 50 | `Volume=…` |
//! | password field "Secret", holding `hunter2` | |
//! | button "Go" | `Go`, and the text "Ready" becomes "Went" |
//! | button "Off", disabled | `Off` |
//! | button "Before" | `Before`, and it is called "After" from then on |
//! | button "Nap" | `Nap`, and then the form hangs for 2 s |
//! | button "Rise" | `Rise`, and 200 ms later the form asks to be in front |
//! | button "Shut" | `Shut`, and it closes its window, and with that the form |
//! | menu File > Save, `cmd+s`, enabled only in front | `Save` |
//! | menu File > Export > As text | `Export` |
//!
//! What the form wrote down decides, never what it shows.

mod front;
mod hanging;
mod once;

use std::time::Duration;

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level, Whose};
use engine::table::Table;

use crate::{
    Action, Answer, App, Chord, Control, Event, Hands, LONGEST_CALL, Menu, Permit, Role, Scope, Ticket,
    Trouble, View, What,
};

/// A platform with the form on it, just opened, behind another app.
pub trait Stage {
    /// The platform.
    fn hands(&self) -> &dyn Hands;
    /// What the form has written down so far.
    fn told(&self) -> Vec<String>;
    /// The app in front, by its run, found out in a way of the stage's own: not from [`Hands::person`] or
    /// anything it goes by.
    fn front(&self) -> Option<u64>;
    /// The controls that work only in front on this platform, by their names. All others have to work from behind.
    fn only_in_front(&self) -> &[&str] {
        &[]
    }
}

/// The result of one test: what went wrong, if anything did.
pub type Result = std::result::Result<(), String>;
/// One test, on a fresh stage.
pub type Test = fn(&dyn Stage) -> Result;

/// Every test, by name.
pub const ALL: [(&str, Test); 21] = [
    ("reads every control, and no secret", reads),
    ("a control keeps its number", numbers_stay),
    ("an app is found by name, and not made up", finds),
    ("text that isn't only shown was told", |s| {
        fills(s, "Name", |c| Action::Write(c, "Ada, 42 €".into()), "Name=Ada, 42 €")
    }),
    ("a number that isn't only shown was told", |s| {
        fills(s, "Volume", |c| Action::Set(c, 80.0), "Volume=80")
    }),
    ("a click on a checkbox was told", |s| fills(s, "News", Action::Press, "News=on")),
    ("a press the app is said to have handled was told", presses),
    ("the cursor goes where it is put, and presses nothing", puts_the_cursor),
    ("a line break in a text is never the Return key", keeps_to_one_line),
    ("an action is over when it has to be", in_time),
    ("reading an app that hangs is over when it has to be", hanging::hangs),
    ("options say whose they are, and a pick is told", picks),
    ("options close without a pick", folds),
    ("what isn't what was judged isn't used", changed),
    ("what is disabled isn't used", disabled),
    ("after what was done, no error says that nothing was", once::said_as_it_is),
    ("waiting ends at the first event, or on time", waits),
    ("menus are read by path and by keys", menus),
    ("what works only in front says so, and the front goes back", front::fronts),
    ("the front goes back on time from an app that hangs", front::gives_back),
    ("an app that comes forward because of a press goes back", front::rises),
];

type Checked<T> = std::result::Result<T, String>;

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Result {
    if ok { Ok(()) } else { Err(what()) }
}

fn app(s: &dyn Stage) -> Checked<App> {
    s.hands().find("Contract").ok_or("the form isn't there".to_owned())
}

fn view(s: &dyn Stage) -> Checked<View> {
    let app = app(s)?;
    timed(s, "read", |h| h.read(&app, Scope::Whole, h.now() + LONGEST_CALL))
        .map_err(|e| format!("read: {e:?}"))
}

/// Runs an operation and sees that it doesn't take too long.
fn timed<T>(s: &dyn Stage, name: &str, op: impl FnOnce(&dyn Hands) -> T) -> T {
    let from = s.hands().now();
    let out = op(s.hands());
    let took = s.hands().now().since(from);
    // A little over is the machine's doing.
    assert!(took <= LONGEST_CALL + Duration::from_millis(500), "{name} took {took:?}");
    out
}

fn control(view: &View, label: &str) -> Checked<Control> {
    view.controls
        .iter()
        .find(|c| c.label == label)
        .cloned()
        .ok_or_else(|| format!("no \"{label}\" in {:#?}", view.controls))
}

/// Leave to do anything, always for the same agent: these tests are about the hands, not the guard.
fn permit(s: &dyn Stage, action: Action) -> Checked<Permit> {
    let caller = Caller { agent: Some(Whose::Connection(1)), ..Caller::at(Level::Full) };
    let table = Table::new(caller, Vec::new());
    let view = view(s)?;
    let case = Case {
        app: app(s)?,
        action,
        view: &view,
        gone: &[],
        marked: false,
        stood: false,
        now: s.hands().now(),
    };
    match Guard::default().judge(&table, case, None) {
        Verdict::Go(permit) => Ok(permit),
        no => Err(format!("{no:?}")),
    }
}

/// Does it, and in front if the stage names its control as one that works only there.
fn act(s: &dyn Stage, action: Action) -> Checked<(Answer, Ticket)> {
    let permit = permit(s, action)?;
    let (ticket, told) = (permit.ticket(), s.told());
    let name = permit.action().control().map_or(String::new(), |c| c.label.clone());
    match timed(s, "act", |h| h.act(permit, h.now() + LONGEST_CALL)) {
        Ok(answer) => Ok((answer, ticket)),
        Err(Trouble::NeedsFront(unused)) => {
            ensure(s.told() == told, || format!("it says it needs the front, and did it: {:?}", s.told()))?;
            ensure(s.only_in_front().contains(&&*name), || format!("\"{name}\" has to work from behind"))?;
            front::lent(s, unused)
        }
        Err(Trouble::NeedsPause(unused)) => {
            ensure(s.told() == told, || format!("it says it needs a pause, and did it: {:?}", s.told()))?;
            let (still, end) = (engine::Limits::default().still, s.hands().now() + Duration::from_secs(10));
            while s.hands().person().idle < still {
                ensure(s.hands().now() < end, || "the person's hands are never still".to_owned())?;
                s.hands().events(&app(s)?, s.hands().now() + Duration::from_millis(50));
            }
            let paused = Guard::default().paused(unused, s.hands().now());
            let done = timed(s, "act", |h| h.act(paused, h.now() + LONGEST_CALL));
            done.map(|answer| (answer, ticket)).map_err(|e| format!("act after a pause: {e:?}"))
        }
        Err(e) => Err(format!("act: {e:?}")),
    }
}

/// Waits for something to be true, going by events.
fn until(s: &dyn Stage, what: &str, mut done: impl FnMut(&[Event]) -> Checked<bool>) -> Result {
    let app = app(s)?;
    let end = s.hands().now() + Duration::from_secs(3);
    let mut events: Vec<Event> = Vec::new();
    while !done(&events)? {
        ensure(s.hands().now() < end, || {
            format!("{what}: not within 3 s; told {:?}, heard {events:?}", s.told())
        })?;
        let next = end.min(s.hands().now() + Duration::from_millis(100));
        events.extend(s.hands().events(&app, next));
    }
    Ok(())
}

/// A platform that says the app heard of something has to be right. If it says it doesn't know, that is
/// allowed: the receipt will then say `sent`.
fn heard(s: &dyn Stage, (answer, ticket): (Answer, Ticket), line: &str) -> Result {
    match answer {
        Answer::Shown | Answer::PutBack => return Ok(()),
        Answer::Silent => return Err("the form answers, so silence is wrong".to_owned()),
        Answer::Handled => {
            ensure(s.told().iter().any(|t| t == line), || {
                format!("said to be handled, but told {:?}", s.told())
            })?;
        }
        Answer::Promised => until(s, "the app's word for it", |events| {
            Ok(events.iter().any(|e| e.what == What::Handled(ticket)))
        })?,
        Answer::Told => {}
    }
    until(s, line, |_| Ok(s.told().iter().any(|t| t == line)))
}

fn reads(s: &dyn Stage) -> Result {
    let from = s.hands().now();
    let v = view(s)?;
    ensure(v.at >= from && v.at <= s.hands().now(), || {
        "a view is stamped with the time it was read".to_owned()
    })?;
    let roles = [
        ("Name", Role::Field),
        ("News", Role::Checkbox),
        ("Plan", Role::Popup),
        ("Volume", Role::Slider),
        ("Secret", Role::Field),
        ("Go", Role::Button),
    ];
    for (label, role) in roles {
        let c = control(&v, label)?;
        ensure(c.role == role, || format!("{label} is a {:?}", c.role))?;
        ensure(c.secure == (label == "Secret"), || format!("{label}: secure is {}", c.secure))?;
    }
    ensure(control(&v, "Plan")?.value == "Free", || "the pop-up shows its option".to_owned())?;
    ensure(control(&v, "Off")?.disabled, || "a disabled button says so".to_owned())?;
    ensure(v.texts().any(|t| t == "Ready"), || "plain text is read".to_owned())?;
    ensure(!v.shows("hunter2") && !format!("{v:?}").contains("hunter2"), || {
        "it gave a password away".to_owned()
    })
}

fn numbers_stay(s: &dyn Stage) -> Result {
    let ids = |v: View| v.controls.iter().map(|c| c.id).collect::<Vec<_>>();
    let first = ids(view(s)?);
    let mut each = first.clone();
    each.sort_unstable();
    each.dedup();
    ensure(each.len() == first.len(), || "two controls share a number".to_owned())?;
    ensure(first == ids(view(s)?), || "numbers changed between two reads".to_owned())
}

fn finds(s: &dyn Stage) -> Result {
    let app = app(s)?;
    ensure(app.running, || "the form is running".to_owned())?;
    ensure(s.hands().apps().iter().any(|a| a.run == app.run), || "the form isn't listed".to_owned())?;
    ensure(s.hands().find("no app has this name").is_none(), || "found an app that isn't there".to_owned())?;
    let gone = App { run: u64::MAX, ..app };
    ensure(
        matches!(s.hands().read(&gone, Scope::Whole, s.hands().now() + LONGEST_CALL), Err(Trouble::Gone)),
        || "read an app that is gone".to_owned(),
    )
}

fn fills(s: &dyn Stage, label: &str, action: impl Fn(Control) -> Action, line: &str) -> Result {
    let c = control(&view(s)?, label)?;
    let done = act(s, action(c))?;
    heard(s, done, line)
}

fn presses(s: &dyn Stage) -> Result {
    let go = control(&view(s)?, "Go")?;
    let done = act(s, Action::Press(go))?;
    heard(s, done, "Go")?;
    until(s, "the text it changes", |_| Ok(view(s)?.shows("Went")))
}

fn puts_the_cursor(s: &dyn Stage) -> Result {
    let name = control(&view(s)?, "Name")?;
    act(s, Action::Focus(name.clone()))?;
    until(s, "the cursor", |_| Ok(view(s)?.focus == Some(name.id)))?;
    // A platform may say that it can't put it on a button. It may not press it.
    let go = control(&view(s)?, "Go")?;
    let _ = act(s, Action::Focus(go));
    let app = app(s)?;
    s.hands().events(&app, s.hands().now() + Duration::from_millis(200));
    ensure(s.told().is_empty(), || format!("putting the cursor there told {:?}", s.told()))
}

fn keeps_to_one_line(s: &dyn Stage) -> Result {
    let name = control(&view(s)?, "Name")?;
    // It may refuse, and a field of one line may drop the break.
    let _ = act(s, Action::Write(name, "one\ntwo".into()));
    let app = app(s)?;
    s.hands().events(&app, s.hands().now() + Duration::from_millis(200));
    ensure(s.told().iter().all(|t| t.starts_with("Name=")), || format!("it also told {:?}", s.told()))
}

fn in_time(s: &dyn Stage) -> Result {
    let go = control(&view(s)?, "Go")?;
    let (permit, from) = (permit(s, Action::Press(go))?, s.hands().now());
    let limit = Duration::from_millis(250);
    let _ = s.hands().act(permit, from + limit);
    let took = s.hands().now().since(from);
    // A little over is the machine's doing.
    let over = limit + Duration::from_millis(100);
    ensure(took <= over, || format!("{limit:?} became {took:?}"))?;
    // A window that can't be read in no time says so, and isn't waited for.
    let (app, from) = (app(s)?, s.hands().now());
    let _ = s.hands().read(&app, Scope::Whole, from);
    let took = s.hands().now().since(from);
    ensure(took <= over, || format!("reading was to be over at once, and took {took:?}"))
}

fn picks(s: &dyn Stage) -> Result {
    let plan = control(&view(s)?, "Plan")?;
    act(s, Action::Unfold(plan.clone()))?;
    until(s, "its options", |_| Ok(view(s)?.options(plan.id).count() == 2))?;
    let showing = view(s)?;
    let team = showing.options(plan.id).find(|o| o.label == "Team").cloned().ok_or("no option Team")?;
    let done = act(s, Action::Pick { of: plan.clone(), option: team })?;
    heard(s, done, "Plan=Team")?;
    until(s, "the list to close", |_| Ok(view(s)?.options(plan.id).next().is_none()))?;
    ensure(control(&view(s)?, "Plan")?.value == "Team", || "it shows another option".to_owned())
}

fn folds(s: &dyn Stage) -> Result {
    let plan = control(&view(s)?, "Plan")?;
    act(s, Action::Unfold(plan.clone()))?;
    until(s, "its options", |_| Ok(view(s)?.options(plan.id).next().is_some()))?;
    act(s, Action::Fold(plan.clone()))?;
    until(s, "the list to close", |_| Ok(view(s)?.options(plan.id).next().is_none()))?;
    ensure(!s.told().iter().any(|t| t.starts_with("Plan=")), || "closing picked something".to_owned())
}

fn changed(s: &dyn Stage) -> Result {
    let before = control(&view(s)?, "Before")?;
    let stale = permit(s, Action::Press(before.clone()))?;
    act(s, Action::Press(before))?;
    until(s, "its new name", |_| Ok(view(s)?.shows("After")))?;
    let told = s.told().len();
    let used = s.hands().act(stale, s.hands().now() + LONGEST_CALL);
    ensure(matches!(used, Err(Trouble::Changed | Trouble::Gone)), || {
        format!("used what had changed: {used:?}")
    })?;
    ensure(s.told().len() == told, || "the form was told of it".to_owned())
}

fn disabled(s: &dyn Stage) -> Result {
    let off = control(&view(s)?, "Off")?;
    let used = s.hands().act(permit(s, Action::Press(off))?, s.hands().now() + LONGEST_CALL);
    ensure(matches!(used, Err(Trouble::Disabled)), || format!("{used:?}"))
}

fn waits(s: &dyn Stage) -> Result {
    let (h, app) = (s.hands(), app(s)?);
    let limit = Duration::from_millis(200);
    // Whatever opening it brought comes first, and some of it late: once 214 ms after the one before (macOS 26, run 52198521034).
    let end = h.now() + Duration::from_secs(10);
    let took = loop {
        let from = h.now();
        let none = h.events(&app, from + limit).is_empty();
        let took = h.now().since(from);
        if none {
            break took;
        }
        ensure(h.now() < end, || "it was never still for so long".to_owned())?;
    };
    ensure(took >= limit, || format!("came back after {took:?} with nothing"))?;
    ensure(took < limit * 3, || format!("a wait of {limit:?} took {took:?}"))?;
    let go = control(&view(s)?, "Go")?;
    act(s, Action::Press(go))?;
    let from = h.now();
    let some = h.events(&app, from + Duration::from_secs(3));
    ensure(!some.is_empty(), || "nothing was heard of a change".to_owned())?;
    ensure(some.iter().all(|e| e.at <= h.now()), || "an event from the future".to_owned())?;
    ensure(h.now().since(from) < Duration::from_secs(2), || "the wait didn't end with the event".to_owned())
}

/// Something in the form is used, as an agent has to before a key or a menu's command: the form was there before it came, so until
/// then the person may be the one who works in it.
fn begins(s: &dyn Stage) -> Result {
    let done = act(s, Action::Press(control(&view(s)?, "Go")?))?;
    heard(s, done, "Go")
}

fn menus(s: &dyn Stage) -> Result {
    let (h, app) = (s.hands(), app(s)?);
    begins(s)?;
    let under = |path: &[&str]| {
        let path: Vec<String> = path.iter().map(|&p| p.to_owned()).collect();
        let items = h.menu(&app, Menu::Under(&path), h.now() + LONGEST_CALL).map_err(|e| format!("{e:?}"))?;
        Ok::<_, String>(items.into_iter().map(|i| (i.path.join(" > "), i.leads)).collect::<Vec<_>>())
    };
    ensure(under(&[])?.contains(&("File".into(), true)), || "no File menu".to_owned())?;
    let file = under(&["File"])?;
    ensure(file.contains(&("File > Save".into(), false)), || format!("no Save in {file:?}"))?;
    ensure(file.contains(&("File > Export".into(), true)), || format!("no Export in {file:?}"))?;
    ensure(under(&["File", "Export"])? == [("File > Export > As text".to_owned(), false)], || {
        "Export".to_owned()
    })?;
    let keys = |keys: &str| {
        h.menu(&app, Menu::Keys(&Chord::parse(keys).unwrap_or_default()), h.now() + LONGEST_CALL)
    };
    let save = keys("cmd+s").map_err(|e| format!("{e:?}"))?;
    ensure(save.len() == 1 && save[0].path == ["File", "Save"], || format!("cmd+s is {save:?}"))?;
    ensure(keys("cmd+shift+s").is_ok_and(|k| k.is_empty()), || "keys that stand for nothing".to_owned())?;
    let export = h
        .menu(&app, Menu::Under(&["File".into(), "Export".into()]), h.now() + LONGEST_CALL)
        .map_err(|e| format!("{e:?}"))?;
    let done = act(s, Action::Menu(export[0].clone()))?;
    heard(s, done, "Export")
}
