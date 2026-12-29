//! A page calls itself something else while the person reads the question: "(2) Inbox", or the next song. That alone is
//! no reason to ask once more. Another tab, another address or anything else that the question was about is.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::{Desk, ONCE_MORE};
use engine::Call;
use engine::guard::{Ask, Question, Said};
use hands::fake::{Does, Fake, FakeApp, Widget, w};
use hands::{Clipboard, Holds, Kind, Place, Role};
use serde_json::json;

const WINDOW: usize = 0;
const TAB: usize = 1;
const CLOSE: usize = 2;
const OTHER: usize = 3;
const ADDRESS: usize = 4;
const PAGE: usize = 5;
const HEADING: usize = 6;
const SEND: usize = 7;
const FIELD: usize = 8;

/// What a page of another website is asked about first.
const OTHER_SITE: &str = "open and use other.example.com";

/// This happens while they read. They say yes, and no once it is something else.
struct Meanwhile<'a>(&'a Fake, &'a (dyn Fn(&mut FakeApp) + Sync), Mutex<Vec<String>>);

impl Ask for Meanwhile<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.2.lock().unwrap().push(question.what.clone());
        (self.1)(&mut self.0.world().apps[0]);
        common::only_this(question)
    }
}

/// A browser with two tabs, the first of which is selected, and a button in its page.
fn app(kind: Kind, called: &str) -> FakeApp {
    let used = |name: &str| vec![Does::Record(name.into())];
    let mut widgets = vec![
        w(Role::Window, &format!("{called} - App")),
        w(Role::Tab, called),
        w(Role::Button, "Close").does(used("closed")),
        w(Role::Tab, "News"),
        w(Role::Field, "Address").holds("example.com/inbox/1"),
        w(Role::Page, called).in_page(),
        w(Role::Heading, "To Ana").in_page(),
        w(Role::Button, "Send").in_page().does(used("sent")),
        w(Role::Field, "Message").in_page().holds("abc"),
        w(Role::Button, "Share").does(used("shared")),
    ];
    for (at, depth) in [(CLOSE, 2), (HEADING, 2), (SEND, 2), (FIELD, 2)] {
        widgets[at].control.depth = depth;
    }
    widgets[TAB].control.selected = true;
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = kind;
    app
}

fn calls_itself(app: &mut FakeApp, name: &str) {
    app.widgets[WINDOW].control.label = format!("{name} - App");
    for at in [TAB, PAGE] {
        app.widgets[at].control.label = name.into();
    }
}

/// Whether the person is asked once more about using this, and what has been used then.
fn asked(app: FakeApp, target: &str, meanwhile: &(dyn Fn(&mut FakeApp) + Sync)) -> (bool, Vec<String>) {
    does(app, ("click", target), meanwhile)
}

fn does(
    app: FakeApp,
    (verb, target): (&str, &str),
    meanwhile: &(dyn Fn(&mut FakeApp) + Sync),
) -> (bool, Vec<String>) {
    let desk = Desk::new(vec![app]);
    desk.fake.world().clipboard = Some(Clipboard { holds: Holds::Plain, count: 0 });
    let person = Meanwhile(&desk.fake, meanwhile, Mutex::default());
    let steps = json!([{"do": verb, "target": target, "risky": true}]);
    let _ = desk.engine.act(&Call { person: &person, ..desk.call() }, "App", &steps);
    let asked = person.2.into_inner().unwrap();
    let again: Vec<bool> =
        asked.iter().map(|what| what.starts_with(ONCE_MORE) || what == OTHER_SITE).collect();
    assert!(again == [false] || again == [false, true], "{asked:?}");
    (again.len() == 2, desk.record())
}

/// With the cursor in the page's field, where Return sends, and a menu.
fn writing(mut app: FakeApp) -> FakeApp {
    for (path, keys) in [("Edit > Paste", "cmd+v"), ("File > Close Tab", "cmd+w")] {
        app = app.item(path, keys, vec![Does::Record("done".into())], false);
    }
    app.focus = Some(app.widgets[FIELD].control.id);
    app.default = Some(app.widgets[SEND].control.id);
    app
}

fn inbox() -> FakeApp {
    app(Kind::Browser, "(1) Inbox")
}

#[test]
fn a_page_may_call_itself_something_else() {
    let sent = (false, vec!["sent".to_owned()]);
    assert_eq!(asked(inbox(), "Send", &|_| ()), sent);
    for name in ["(2) Inbox", "The next song", ""] {
        assert_eq!(asked(inbox(), "Send", &|app| calls_itself(app, name)), sent, "{name}");
    }
    assert_eq!(asked(inbox(), "Send", &|app| app.widgets[OTHER].control.label = "News (3)".into()), sent);
}

#[test]
fn whatever_else_changes_is_asked_about_again() {
    let no = (true, Vec::new());
    let other_tab = |app: &mut FakeApp| {
        app.widgets[TAB].control.selected = false;
        app.widgets[OTHER].control.selected = true;
    };
    assert_eq!(asked(inbox(), "Send", &other_tab), no, "another tab");
    let address = |app: &mut FakeApp| app.widgets[ADDRESS].control.value = "example.com/inbox/2".into();
    assert_eq!(asked(inbox(), "Send", &address), no, "another address");
    let heading = |app: &mut FakeApp| app.widgets[HEADING].control.label = "To everyone".into();
    assert_eq!(asked(inbox(), "Send", &heading), no, "what stands in the page");
}

/// It is on another website then, also if it is called the same and the address isn't shown. A yes to using that one is no yes to
/// the step.
#[test]
fn nothing_is_done_on_another_website() {
    let moves = |app: &mut FakeApp| {
        for at in [PAGE, HEADING, SEND] {
            app.widgets[at].control.place = Place::page("https://other.example.com/", None);
        }
    };
    assert_eq!(asked(inbox(), "Send", &moves), (true, Vec::new()));
}

/// With the cursor in the page, what is put in goes there, and so does Return. "Close Tab" is the browser's all the same.
#[test]
fn only_what_goes_into_the_page_is_in_it() {
    let ways = [
        (("press", "cmd+v"), Some("done")),
        (("menu", "Edit > Paste"), Some("done")),
        (("press", "return"), Some("sent")),
        (("press", "cmd+return"), Some("sent")),
        (("press", "cmd+w"), None),
        (("menu", "File > Close Tab"), None),
    ];
    for (step, done) in ways {
        let done: Vec<_> = done.map(str::to_owned).into_iter().collect();
        assert_eq!(
            does(writing(inbox()), step, &|app| calls_itself(app, "(2) Inbox")),
            (done.is_empty(), done),
            "{step:?}"
        );
    }
}

/// The question says whom something is for and what a sum is for, and it can have both from the page's name.
#[test]
fn a_name_that_the_question_says_counts() {
    let no = (true, Vec::new());
    assert_eq!(asked(app(Kind::Browser, "To: Ana"), "Send", &|app| calls_itself(app, "To: Bob")), no);
    let mut order = app(Kind::Browser, "Ana's order");
    order.widgets[HEADING].control.label = "$20".into();
    assert_eq!(asked(order, "Send", &|app| calls_itself(app, "Bob's order")), no);
}

/// What is missing could say that it is another.
#[test]
fn in_a_page_that_was_not_read_whole_the_name_counts() {
    let mut cut = inbox();
    cut.cut = true;
    assert_eq!(asked(cut, "Send", &|app| calls_itself(app, "(2) Inbox")), (true, Vec::new()));
}

/// The question can say these: for how much, and which file or address may go along.
#[test]
fn a_name_with_a_sum_a_file_or_an_address_in_it_counts() {
    let names = [
        ("Order for $20", "Order for $900"),
        ("plan.pdf", "salaries.pdf"),
        ("Order", "Order for $900"),
        ("ana@example.com", "bob@example.com"),
    ];
    for (was, is) in names {
        for step in [("click", "Send"), ("press", "cmd+v")] {
            let came = does(writing(app(Kind::Browser, was)), step, &|app| calls_itself(app, is));
            assert_eq!(came, (true, Vec::new()), "{was}, then {is}: {step:?}");
        }
    }
}

/// What belongs to the browser is done to the tab or the window that it is called by, and no other app has pages.
#[test]
fn outside_a_page_the_name_counts() {
    let other = |app: &mut FakeApp| calls_itself(app, "(2) Inbox");
    assert_eq!(asked(inbox(), "Close", &other), (true, Vec::new()), "the tab that is closed");
    assert_eq!(asked(inbox(), "Share", &other), (true, Vec::new()), "the browser's own button for the page");
    let mail = app(Kind::Ordinary, "(1) Inbox");
    assert_eq!(asked(mail, "Send", &other), (true, Vec::new()), "another app");
}

/// Its dialog has no name, so the question names the window around it.
#[test]
fn the_window_around_a_dialog_counts() {
    let mut widgets = vec![
        w(Role::Window, "First draft"),
        w(Role::Dialog, ""),
        w(Role::Text, "It can't be undone."),
        w(Role::Button, "Delete").does(vec![Does::Record("deleted".into())]),
    ];
    for (widget, depth) in widgets.iter_mut().zip([0, 1, 2, 2]) {
        widget.control.depth = depth;
    }
    let drafts = || FakeApp::new(1, "App", widgets.clone());
    assert_eq!(asked(drafts(), "Delete", &|_| ()), (false, vec!["deleted".to_owned()]));
    let other = |app: &mut FakeApp| app.widgets[WINDOW].control.label = "Last draft".into();
    assert_eq!(asked(drafts(), "Delete", &other), (true, Vec::new()));
}

/// A browser puts how much memory a tab uses behind its name, and that changes all the time.
#[test]
fn a_tab_is_told_without_its_memory() {
    let told = |widget: Widget| widget.control.without_memory().label;
    let (long, short) = ("Tips - Memory usage - 2 - Memory usage - 17.7 MB", "Tips - Memory usage - 2");
    assert_eq!(told(w(Role::Tab, long)), short);
    assert_eq!(told(w(Role::Tab, "Tips")), "Tips");
    // Nobody but the browser puts it there.
    assert_eq!(told(w(Role::Tab, long).in_page()), long);
    assert_eq!(told(w(Role::Button, long)), long);
}
