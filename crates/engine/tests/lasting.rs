//! Which questions can have a yes that lasts, and what such a yes is for: nothing but what the question named.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::time::Duration;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::Caller;
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Role, Tick};
use serde_json::json;

const MONEY: &str = "it is about money";
const LEFT_OUT: &str = "not all of it is told here";
const OF_WHAT: &str = "it doesn't say what it is done to";

struct Person(Said, Mutex<Vec<Question>>);

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn desk(widgets: Vec<Widget>) -> Desk {
    let mut desk = Desk::new(vec![FakeApp::new(1, "Post", widgets)]);
    desk.caller = Caller { job: Some("a".into()), ..common::here() };
    desk
}

/// Clicks it, and gives this answer to every question.
fn click(desk: &Desk, button: &str, said: Said) -> Vec<Question> {
    let person = Person(said, Mutex::default());
    desk.engine.act(
        &Call { person: &person, ..desk.call() },
        "Post",
        &json!([{"do": "click", "target": button}]),
    );
    person.1.into_inner().unwrap()
}

/// The one question that this comes to.
fn asked(widgets: Vec<Widget>, button: &str) -> Question {
    let mut all = click(&desk(widgets), button, Said::No);
    assert_eq!(all.len(), 1, "{button}: {all:?}");
    all.remove(0)
}

/// Whether "always", said to this, lets it through once control 2 says something else.
fn covers(widgets: Vec<Widget>, button: &str, next: &str) -> bool {
    let mut desk = desk(widgets);
    let first = click(&desk, button, Said::Always);
    let always = first[0].always.clone();
    desk.caller.kept.push(always.unwrap_or_else(|| panic!("{:?}: {}", first[0].each_time, first[0].what)));
    assert_eq!(click(&desk, button, Said::No), [], "the very same again");
    desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(2, next.into()));
    desk.fake.pass(Duration::from_millis(10));
    click(&desk, button, Said::No).is_empty()
}

fn window(rest: Vec<Widget>) -> Vec<Widget> {
    [vec![w(Role::Window, "Post")], rest].concat()
}

/// A dialog with this question and button, over these.
fn over(behind: Vec<Widget>, question: &str, button: &str) -> Vec<Widget> {
    let mut all = window(behind);
    for (depth, mut one) in
        [(1, w(Role::Dialog, "Post")), (2, w(Role::Text, question)), (2, w(Role::Button, button))]
    {
        one.control.depth = depth;
        all.push(one);
    }
    all
}

#[test]
fn paying_is_asked_each_time() {
    let pays = ["Pay now", "Buy now", "Place order", "Order now", "Subscribe", "Subscribe for $5.00 a month"];
    for button in pays {
        let q = asked(window(vec![w(Role::Button, button)]), button);
        assert!(q.always.is_none() && q.for_job.is_none() && q.never.is_some(), "{button}: {q:?}");
        assert_eq!(q.each_time, Some(MONEY), "{button}");
    }
    // Also if the agent calls it risky itself.
    let desk = self::desk(window(vec![w(Role::Button, "Pay now")]));
    let person = Person(Said::No, Mutex::default());
    let steps = json!([{"do": "click", "target": "Pay now", "risky": true}]);
    desk.engine.act(&Call { person: &person, ..desk.call() }, "Post", &steps);
    assert!(person.1.lock().unwrap()[0].never.is_some());
    // Where that is an option, "never" isn't for its whole list.
    let desk = self::desk(window(vec![w(Role::Popup, "Plan").holds("Free").offers(&["Free", "Pay $49.00"])]));
    let person = Person(Said::No, Mutex::default());
    let steps = json!([{"do": "choose", "target": "Plan", "text": "Pay $49.00", "risky": true}]);
    desk.engine.act(&Call { person: &person, ..desk.call() }, "Post", &steps);
    let never = person.1.lock().unwrap()[0].never.clone();
    assert!(never.as_ref().is_none_or(|rule| rule.control.as_deref() != Some("Plan")), "{never:?}");
    // Whatever it is called, and whatever else it does.
    for button in ["Zorp", "Send", "Pay and send"] {
        let rest = vec![w(Role::Text, "Total: $49.00"), w(Role::Button, button)];
        let q = asked(window(rest), button);
        assert!(q.always.is_none() && q.for_job.is_none() && q.never.is_some(), "{button}: {q:?}");
        assert_eq!(q.each_time, Some(MONEY), "{button}");
    }
}

#[test]
fn a_yes_for_the_job_is_none_to_a_sum_that_comes_later() {
    let desk = desk(window(vec![w(Role::Text, "Nothing yet"), w(Role::Button, "Zorp")]));
    assert_eq!(click(&desk, "Zorp", Said::Job).len(), 1);
    assert_eq!(click(&desk, "Zorp", Said::No).len(), 0);
    desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(2, "Total: $49.00".into()));
    desk.fake.pass(Duration::from_millis(10));
    assert_eq!(click(&desk, "Zorp", Said::No).len(), 1);
}

/// Neither its name nor its question tells the next message from this one.
#[test]
fn what_does_not_say_what_it_is_done_to_is_asked_each_time() {
    let mail = || vec![w(Role::Text, "Lunch on Friday")];
    for question in
        ["Delete this message?", "Delete Message?", "Delete 3 messages?", "It moves to \"Trash\". Sure?"]
    {
        let q = asked(over(mail(), question, "Delete"), "Delete");
        assert_eq!((q.each_time, q.always.is_none()), (Some(OF_WHAT), true), "{}", q.what);
    }
    for question in ["Delete \"Lunch on Friday\"?", "Delete lunch.pdf?", "Delete 'Lunch'?"] {
        let q = asked(over(mail(), question, "Delete"), "Delete");
        assert_eq!((q.each_time, q.always.is_some()), (None, true), "{}", q.what);
    }
    let mut titled = over(mail(), "It can't be undone.", "Delete");
    let mut heading = w(Role::Heading, "Delete message");
    heading.control.depth = 2;
    titled.insert(3, heading);
    let q = asked(titled, "Delete");
    assert_eq!((q.each_time, q.always.is_none()), (Some(OF_WHAT), true), "{}", q.what);
    let under = vec![w(Role::Heading, "Lunch on Friday"), w(Role::Button, "Delete")];
    assert!(asked(window(under), "Delete").always.is_some());
    let file = vec![w(Role::Text, "lunch.pdf"), w(Role::Button, "Delete")];
    assert!(asked(window(file), "Delete").always.is_some());
    assert!(asked(window(vec![w(Role::Button, "Delete")]), "Delete").always.is_none());
    let mut row = w(Role::Row, "Lunch on Friday");
    row.control.selected = true;
    let q = asked(over(vec![row], "Delete this message?", "Delete"), "Delete");
    assert!(q.always.is_some(), "{}", q.what);
}

#[test]
fn always_in_a_question_is_for_all_that_stands_behind_it() {
    let mail = || vec![w(Role::Field, "Subject").holds("Lunch")];
    for (question, button) in [("Delete \"Lunch\"?", "Delete"), ("Zorp \"Lunch\"?", "Zorp")] {
        assert!(!covers(over(mail(), question, button), button, "The contract"), "{button}");
    }
    let own = |rest: Vec<Widget>| [window(mail()), vec![w(Role::Window, "Question")], rest].concat();
    assert!(!covers(own(vec![w(Role::Button, "Zorp")]), "Zorp", "The contract"));
    // One that shows much isn't a question.
    let rows = (0..45).map(|i| w(Role::Text, &format!("Line {i}"))).collect::<Vec<_>>();
    let list = own([rows, vec![w(Role::Button, "Zorp")]].concat());
    let q = asked(list, "Zorp");
    assert!(!q.always.is_some_and(|rule| rule.exactly.unwrap().contains("Lunch")));
    // One with a field of its own may ask as well, and say it without a question mark.
    let form = own(vec![w(Role::Field, "Name").holds("Ana"), w(Role::Button, "Zorp")]);
    assert!(!covers(form, "Zorp", "The contract"));
}

#[test]
fn what_is_left_out_is_asked_each_time() {
    let mut row = w(Role::Row, "");
    row.control.selected = true;
    let mut ticked = w(Role::Checkbox, "");
    ticked.control.tick = Some(Tick::On);
    let to = || w(Role::Field, "To").holds("ana@example.org");
    for (rest, button) in
        [(vec![w(Role::Field, "Subject").holds("Lunch")], "Send"), (vec![to(), row], "Send")]
    {
        let q = asked(window([rest, vec![w(Role::Button, button)]].concat()), button);
        assert_eq!((q.each_time, q.always.is_none()), (Some(LEFT_OUT), true), "{}", q.what);
    }
    // It couldn't be read, so it could be anything.
    let q = asked(window(vec![to(), ticked, w(Role::Button, "Send")]), "Send");
    assert!(q.always.is_none() && q.what.contains("a checkbox with no name on"), "{q:?}");
    let q = asked(window(vec![to(), w(Role::Button, "Send")]), "Send");
    assert!(q.always.is_some() && q.each_time.is_none(), "{q:?}");
}

/// A rule is stored, and shown in a list.
#[test]
fn a_secret_behind_a_question_is_kept_in_no_rule() {
    let q = asked(over(vec![w(Role::Field, "Card number").holds("4111")], "Zorp \"it\"?", "Zorp"), "Zorp");
    assert!(q.always.is_none(), "{q:?}");
}
