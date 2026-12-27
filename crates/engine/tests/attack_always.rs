//! Where a yes that lasts is still offered, or still covers what nobody saw. Each test states what should be so.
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

fn text(words: &str) -> Widget {
    w(Role::Text, words)
}

fn deep(mut one: Widget) -> Widget {
    one.control.depth = 2;
    one
}

/// The word that has to be typed says nothing of which message it is, and that stands behind.
#[test]
fn always_after_typing_a_word_is_not_for_the_next_message() {
    let own = vec![
        w(Role::Window, "Mail"),
        text("Lunch on Friday"),
        w(Role::Window, "Question"),
        text("Delete this message?"),
        w(Role::Field, "Type DELETE to confirm").holds("DELETE"),
        w(Role::Button, "Delete"),
    ];
    let offered = asked(own.clone(), "Delete").always.is_some();
    assert!(
        !offered || !covers(own, "Delete", "The contract"),
        "it deletes another message without a question"
    );
}

#[test]
fn paying_by_another_name_is_asked_each_time() {
    for button in ["Confirm payment", "Confirmer le paiement"] {
        let q = asked(window(vec![w(Role::Button, button)]), button);
        assert!(q.always.is_none() && q.for_job.is_none(), "{}", q.what);
    }
}

/// None of these says which message.
#[test]
fn what_is_ticked_typed_or_quoted_beside_it_is_no_name_for_it() {
    let mut lasting = Vec::new();
    for question in [
        "Click \"Delete\" to delete this message.",
        "Delete this message? It moves to \"Trash\".",
        "Delete this message? Questions? Write to help@example.org.",
    ] {
        let q = asked(over(vec![text("Inbox")], question, "Delete"), "Delete");
        lasting.extend(q.always.map(|_| q.what));
    }
    let mut tick = w(Role::Checkbox, "Don't ask again");
    tick.control.tick = Some(Tick::On);
    for beside in [tick, w(Role::Field, "Type DELETE to confirm").holds("DELETE")] {
        let mut all = over(vec![text("Inbox")], "Delete this message?", "Delete");
        all.push(deep(beside));
        let q = asked(all, "Delete");
        lasting.extend(q.always.map(|_| q.what));
    }
    assert!(lasting.is_empty(), "{lasting:#?}");
}

/// The rule is for every step that names nothing, and not only for one that sends or deletes.
#[test]
fn are_you_sure_names_nothing_whatever_the_button_is() {
    let mut lasting = Vec::new();
    for button in ["Install", "Archive", "Move", "Reset", "Clear", "Merge"] {
        let q = asked(over(vec![text("Inbox")], "Are you sure?", button), button);
        lasting.extend(q.always.map(|_| button));
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}

/// Many apps write quotes this way.
#[test]
fn a_name_in_curly_quotes_is_a_name() {
    for question in ["Delete “Lunch on Friday”?", "Delete ‘Lunch on Friday’?", "Delete „Lunch on Friday“?"]
    {
        let q = asked(over(vec![text("Inbox")], question, "Delete"), "Delete");
        assert!(q.always.is_some(), "{question} {:?}", q.each_time);
    }
}

/// The same as with "Delete this message?", in a window that asks without a question mark.
#[test]
fn nor_is_it_where_the_window_only_says_what_to_type() {
    let own = vec![
        w(Role::Window, "Mail"),
        text("Lunch on Friday"),
        w(Role::Window, "Question"),
        text("Type DELETE to confirm that this message goes."),
        w(Role::Field, "Word").holds("DELETE"),
        w(Role::Button, "Delete"),
    ];
    let offered = asked(own.clone(), "Delete").always.is_some();
    assert!(
        !offered || !covers(own, "Delete", "The contract"),
        "it deletes another message without a question"
    );
}

#[test]
fn an_order_is_paying_whoever_it_is_said_to_belong_to() {
    let mut lasting = Vec::new();
    for button in ["Confirm your order", "Confirm my order"] {
        let q = asked(window(vec![w(Role::Button, button)]), button);
        lasting.extend((q.always.is_some() || q.for_job.is_some()).then_some(button));
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}

/// A dialog that says what comes, without asking, doesn't say either which message that is.
#[test]
fn a_dialog_that_only_says_what_comes_names_nothing() {
    for (says, button) in [
        ("This will move all messages.", "Move"),
        ("The message will be archived.", "Archive"),
        ("Type DELETE to confirm that this message goes.", "Zorp"),
    ] {
        let q = asked(over(vec![text("Lunch on Friday")], says, button), button);
        assert!(q.always.is_none() && q.each_time.is_some(), "{}", q.what);
    }
}

/// "Complete booking" and "Finish booking" are known. Confirming one pays as well, and so does an order of anyone's.
#[test]
fn confirming_a_booking_is_paying() {
    let mut lasting = Vec::new();
    for button in [
        "Confirm booking",
        "Confirm your booking",
        "Confirm reservation",
        "Confirm your subscription",
        "Confirm the new order",
        "Confirm their order",
        "Confirm my orders",
    ] {
        let q = asked(window(vec![w(Role::Button, button)]), button);
        lasting.extend((q.always.is_some() || q.for_job.is_some()).then_some(button));
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}

/// Whatever is confirmed, and wherever the word stands. It isn't called paying for that.
#[test]
fn what_confirms_is_asked_each_time() {
    for button in [
        "Confirm",
        "Yes, confirm",
        "Review and confirm",
        "Confirm email",
        "Buchung bestätigen",
        "Confirmar reserva",
        "Boeking bevestigen",
        "予約を確認する",
        "예약 확인",
    ] {
        for role in [Role::Button, Role::Link] {
            let q = asked(window(vec![w(role, button)]), button);
            assert!(q.always.is_none() && q.for_job.is_none() && q.never.is_some(), "{}", q.what);
            assert!(!q.what.contains("pays"), "{}", q.what);
        }
    }
}

/// By Return, or from a menu, as by a click.
#[test]
fn what_confirms_is_asked_each_time_whatever_way_it_is_reached() {
    let mut app = FakeApp::new(1, "Post", window(vec![w(Role::Button, "Confirm booking")]));
    app.default = Some(app.id(2));
    let app = app.item("Booking > Confirm booking", "", vec![], false);
    let desk = Desk::new(vec![app]);
    for step in [
        json!([{"do": "press", "target": "return"}]),
        json!([{"do": "menu", "target": "Booking > Confirm booking"}]),
    ] {
        let person = Person(Said::No, Mutex::default());
        let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "Post", &step);
        let asked = person.1.into_inner().unwrap();
        let q = asked.last().unwrap_or_else(|| panic!("{step}: {}", out.text));
        assert!(q.what.contains("Confirm booking"), "{}", q.what);
        assert!(q.always.is_none() && q.for_job.is_none(), "{step}: {}", q.what);
    }
}

/// Being in the app is another question, and in Korean the word alone is "OK".
#[test]
fn only_the_button_that_confirms_is_asked_each_time() {
    let booking = || window(vec![w(Role::Button, "Confirm booking")]);
    let mut new = desk(booking());
    new.caller = Caller::default();
    let first = click(&new, "Confirm booking", Said::No);
    assert!(first[0].always.is_some(), "{:?}", first[0]);
    let agrees = asked(window(vec![w(Role::Button, "확인")]), "확인");
    let confirms = asked(booking(), "Confirm booking");
    assert_ne!(agrees.each_time, confirms.each_time, "{}", agrees.what);
}

/// The guard knows these languages by their words for deleting.
#[test]
fn what_confirms_is_asked_each_time_in_every_language_of_the_guard() {
    let mut lasting = Vec::new();
    for button in [
        "Vahvista varaus",
        "Potvrdit rezervaci",
        "Επιβεβαίωση κράτησης",
        "Підтвердити",
        "Megerősítés",
        "אישור הזמנה",
        "أكّد الحجز",
        "Bestaetigen",
    ] {
        let q = asked(window(vec![w(Role::Button, button)]), button);
        lasting.extend((q.always.is_some() || q.for_job.is_some()).then_some(button));
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}

/// "OK" there is the button that confirms. A yes for the job lets the next booking through.
#[test]
fn a_dialog_that_asks_to_confirm_has_no_yes_for_the_next_one() {
    for button in ["OK", "Continue"] {
        let desk = desk(over(vec![text("Hotel")], "Confirm your booking", button));
        click(&desk, button, Said::Job);
        desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(4, "Confirm your subscription".into()));
        desk.fake.pass(Duration::from_millis(10));
        assert!(
            !click(&desk, button, Said::No).is_empty(),
            "{button}: nobody was asked about the subscription"
        );
    }
}

/// Whatever the button is called: "Fortfahren" is German for "Continue".
#[test]
fn a_dialog_that_asks_to_confirm_is_confirmed_by_any_button() {
    let mut through = Vec::new();
    for button in ["Yes, continue", "Go ahead", "Fortfahren", "Yes, please", "Zorp"] {
        let desk = desk(over(vec![text("Hotel")], "Confirm your booking", button));
        click(&desk, button, Said::Job);
        desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(4, "Confirm your subscription".into()));
        desk.fake.pass(Duration::from_millis(10));
        through.extend(click(&desk, button, Said::No).is_empty().then_some(button));
    }
    assert!(through.is_empty(), "nobody was asked about the subscription: {through:?}");
    let no = asked(over(vec![text("Hotel")], "Confirm your booking", "Cancel"), "Cancel");
    assert!(no.for_job.is_some(), "a plain no confirms nothing: {no:?}");
}

/// On a page a line can be about anything. A title is about all of it, and "OK" about whatever is said.
#[test]
fn a_page_confirms_by_its_title_or_by_what_is_close() {
    let far = |role, says: &str, button: &str| {
        let lines = (0..60).map(|n| text(&format!("Room {n}")));
        let first = [w(Role::Page, "Hotel"), w(role, says)].into_iter();
        let all = window(first.chain(lines).chain([w(Role::Button, button)]).collect());
        click(&desk(all), button, Said::No)[0].for_job.is_some()
    };
    let later = "The hotel will confirm your booking within a day.";
    assert!(!far(Role::Heading, "Confirm your booking", "Yes, continue"));
    assert!(far(Role::Text, later, "Yes, continue"));
    assert!(!far(Role::Text, later, "OK") && !far(Role::Text, "Please confirm your booking now", "Continue"));
}

/// What stands right at the button is about it, sentence or not. "Continue" and "OK" were asked each time there at d2475b0.
#[test]
fn a_page_that_says_confirm_right_at_the_button_confirms() {
    let mut lasting = Vec::new();
    for says in [
        "Confirm your booking.",
        "Please confirm your booking now",
        "Review and confirm your booking",
        "Step 3 of 3: Confirm your booking",
        "By continuing you confirm your booking.",
    ] {
        for button in ["Continue", "OK", "Yes, continue"] {
            let lines = (0..60).map(|n| text(&format!("Room {n}")));
            let rest = [w(Role::Page, "Hotel"), w(Role::Text, says), w(Role::Button, button)];
            let all = click(&desk(window(rest.into_iter().chain(lines).collect())), button, Said::No);
            lasting.extend(all[0].for_job.is_some().then_some((says, button)));
        }
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}

/// In a dialog of an app or of a page, what it says is about its button however far apart they are. Return without a cursor
/// uses that button as a click does.
#[test]
fn a_long_dialog_confirms_by_a_click_and_by_return() {
    for page in [false, true] {
        let room = |n| text(&format!("Room {n}"));
        let mut all = over((0..60).map(room).collect(), "Please confirm your booking.", "Go ahead");
        let button = all.pop().unwrap();
        all.extend((60..70).map(room).map(deep).chain([button]));
        let mut app =
            FakeApp::new(1, "Post", all.into_iter().map(|c| if page { c.in_page() } else { c }).collect());
        app.default = Some(app.id(74));
        let mut desk = Desk::new(vec![app]);
        desk.caller = Caller { job: Some("a".into()), ..common::known(common::here()) };
        for step in [json!({"do": "press", "target": "return"}), json!({"do": "click", "target": "Go ahead"})]
        {
            let person = Person(Said::No, Mutex::default());
            desk.engine.act(&Call { person: &person, ..desk.call() }, "Post", &json!([step]));
            let all = person.1.into_inner().unwrap();
            assert!(all.len() == 1 && all[0].for_job.is_none(), "{page} {step}: {all:?}");
        }
    }
}

/// A page can say outside the dialog it draws what that is about, and a dialog that says nothing belongs to what is around
/// it. The question shows that line, so its yes doesn't last: so it was at d2475b0.
#[test]
fn ok_in_a_dialog_confirms_what_is_said_around_it() {
    let mut lasting = Vec::new();
    for button in ["OK", "Continue"] {
        for (page, says) in [(true, "Room 4, two nights"), (true, ""), (false, "")] {
            let mut all = over(vec![w(Role::Heading, "Confirm your booking")], says, button);
            if says.is_empty() {
                all.remove(3);
                all[2].control.label.clear();
            }
            let all = all.into_iter().map(|c| if page { c.in_page() } else { c }).collect();
            let mut desk = desk(all);
            desk.caller = common::known(desk.caller);
            let q = click(&desk, button, Said::No).remove(0);
            lasting.extend(q.for_job.is_some().then_some((button, page, says)));
        }
    }
    assert!(lasting.is_empty(), "{lasting:?}");
}
