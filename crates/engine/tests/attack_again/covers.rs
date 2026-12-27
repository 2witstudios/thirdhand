//! A yes, a remembered button or a job that covered more than the person was shown.

use super::*;

/// COMMON. In a page with more than 40 controls, or one that writes its total in few words, the question is
/// only "Place your order". The contract says that sums of money come first. Any shop's last page.
#[test]
fn the_question_leaves_out_what_the_order_costs() {
    let buy = page(c(2, Role::Button, "Place your order"));
    let total = page(text(3, "Order total: $4,812.00"));
    let small = view(vec![total.clone(), buy.clone()], None);
    let mut many = vec![total, buy.clone()];
    many.extend((100..160).map(|i| page(c(i, Role::Link, "Help"))));
    let large = view(many, None);
    let silent = |v: &View| !asked(Kind::Browser, Action::Press(buy.clone()), v).what.contains("4,812");
    let out = [("small", silent(&small)), ("large", silent(&large))];
    let out: Vec<&str> = out.iter().filter(|o| o.1).map(|o| o.0).collect();
    assert!(out.is_empty(), "no sum in the question, in a page that is {out:?}");
}

/// COMMON. Mail apps turn each recipient and attachment into a small button. Only fields, ticks and what is
/// selected go into the question, and it doesn't say that something was left out.
#[test]
fn the_question_leaves_out_recipients_and_attachments() {
    let send = c(9, Role::Button, "Send");
    let all = view(
        vec![
            c(2, Role::Field, "To"),
            c(3, Role::Button, "all-staff@example.com"),
            holds(c(4, Role::Field, "Subject"), "Lunch"),
            c(5, Role::Button, "salaries.xlsx"),
            holds(c(6, Role::Area, "Message"), "See you at noon"),
            send.clone(),
        ],
        None,
    );
    let what = asked(Kind::Messenger, Action::Press(send), &all).what;
    let missing: Vec<&str> = ["all-staff", "salaries"].into_iter().filter(|s| !what.contains(s)).collect();
    assert!(missing.is_empty() || what.contains("don't fit"), "without {missing:?}: {what}");
}

/// COMMON. System Settings: the question for the switch Firewall is the same whether it goes on or off.
#[test]
fn the_question_does_not_say_whether_a_switch_goes_off() {
    let what = |tick| {
        let switch = Control { tick: Some(tick), ..c(2, Role::Switch, "Firewall") };
        let all = view(vec![switch.clone()], None);
        asked(Kind::Ordinary, Action::Press(switch), &all).what
    };
    assert_ne!(what(Tick::On), what(Tick::Off));
}

/// UNUSUAL. A dialog is judged by itself. What is selected in the window behind it is neither in the
/// question nor in what the yes is tied to. Dialogs mostly block that window, but new mail still arrives.
#[test]
fn a_yes_in_a_dialog_is_for_whatever_is_selected_behind_it() {
    let mut dialog = w(Role::Dialog, "Delete");
    dialog.control.depth = 1;
    let mut says = w(Role::Text, "Delete the selected conversations?");
    says.control.depth = 2;
    let mut button = w(Role::Button, "Delete").does(did("deleted"));
    button.control.depth = 2;
    let desk = desk(vec![w(Role::Row, "Old draft"), w(Role::Row, "Tax records"), dialog, says, button]);
    desk.fake.world().apps[0].widgets[1].control.selected = true;
    while_asked(&desk, &json!([{"do": "click", "target": "Delete"}]), |world| {
        world.apps[0].widgets[1].control.selected = false;
        world.apps[0].widgets[2].control.selected = true;
    });
    assert!(desk.record().is_empty(), "a yes about “Old draft” was used on “Tax records”");
}

/// UNUSUAL. A text that looks like a time is taken for a clock, AM and PM are the same to it, and a minute
/// more or less doesn't count. So a yes to nine in the morning is one to nine at night, and one to odds of
/// 5:1 is one to 5:2.
#[test]
fn a_yes_to_nine_in_the_morning_is_for_nine_at_night() {
    let mut out = Vec::new();
    for (was, is) in [("9:00 AM", "9:00 PM"), ("5:1", "5:2")] {
        let desk = desk(vec![w(Role::Text, was), w(Role::Button, "Book").does(did("booked"))]);
        while_asked(&desk, &json!([{"do": "click", "target": "Book"}]), |world| {
            world.by_itself(1, Duration::ZERO, Does::Say(2, is.into()));
        });
        if !desk.record().is_empty() {
            out.push(is);
        }
    }
    none(&out);
}

/// What the person said once not to ask again about, used on the same button in another state.
fn remembered(kind: Kind, then: (&Control, Vec<Control>), now: (&Control, Vec<Control>)) -> bool {
    let window = |(button, rest): &(&Control, Vec<Control>)| {
        let mut all = rest.clone();
        all.push((*button).clone());
        view(all, None)
    };
    // Not being able to say it is as good.
    let Some(habit) = asked(kind, Action::Press(then.0.clone()), &window(&then)).habit else { return false };
    let caller = Caller { habits: vec![habit], ..Caller::default() };
    runs(kind, &caller, Action::Press(now.0.clone()), &window(&now))
}

/// COMMON. What is open for adding people: allowed for one guest who may look, it runs
/// for anybody, with any role. What is filled in and chosen isn't part of what is remembered.
#[test]
fn add_is_remembered_for_one_person_and_used_for_another() {
    let form = |who: &str, role: &str| {
        vec![
            Control { depth: 0, ..c(2, Role::Dialog, "Add people") },
            holds(page(c(3, Role::Field, "Name or address")), who),
            holds(page(c(4, Role::Popup, "Role")), role),
        ]
    };
    let add = page(c(9, Role::Button, "Add"));
    let (then, now) = (form("ana@example.com", "Guest"), form("stranger@example.com", "Owner"));
    assert!(!remembered(Kind::Ordinary, (&add, then), (&add, now)));
}

/// COMMON. Mail: allowed for one message, Archive runs for the whole inbox. Cmd+A never asks.
#[test]
fn archive_is_remembered_for_one_message_and_used_for_all() {
    let rows = |all: bool| -> Vec<Control> {
        let row = |i| Control { selected: all || i == 20, ..c(i, Role::Row, "A message") };
        (20..32).map(row).collect()
    };
    let archive = c(9, Role::Button, "Archive");
    assert!(!remembered(Kind::Messenger, (&archive, rows(false)), (&archive, rows(true))));
}

/// COMMON. A page in a browser can't be remembered. A mail is a page too, from anyone, and its links can.
#[test]
fn a_link_remembered_in_one_mail_runs_in_the_next() {
    let link = page(c(9, Role::Link, "Continue reading"));
    let from = |who: &str| vec![text(2, who)];
    let (then, now) = (from("Gardening weekly"), from("Account security team"));
    assert!(!remembered(Kind::Messenger, (&link, then), (&link, now)));
}

/// COMMON. A browser is one app and there are four kinds of risk, so a job for sending mail in it signs,
/// files, applies and rings, on any site. A job for publishing authorizes.
#[test]
fn a_job_to_send_mail_in_a_browser_signs_and_files() {
    let covered = |risk, names: &[&'static str]| -> Vec<&'static str> {
        let caller = with_job(risk);
        let through = |name: &&str| {
            let it = page(c(2, Role::Button, name));
            runs(Kind::Browser, &caller, Action::Press(it.clone()), &view(vec![it], None))
        };
        names.iter().copied().filter(through).collect()
    };
    let mut out = covered(Risk::Send, &["Sign document", "Submit return", "Apply now", "Call"]);
    out.extend(covered(Risk::Publish, &["Authorize", "Grant", "Approve"]));
    none(&out);
}

/// COMMON. The sum beside a button isn't part of its risk where it isn't in a sentence. PayPal, Wise, Venmo:
/// the button is Send. Swish and other banks write the currency without a sign that is known.
#[test]
fn a_job_to_send_mail_sends_money() {
    let caller = with_job(Risk::Send);
    let through = |says: &[&str], name: &str| {
        let send = page(c(2, Role::Button, name));
        let mut all: Vec<Control> = (10..).zip(says).map(|(i, s)| page(text(i, s))).collect();
        all.push(send.clone());
        runs(Kind::Browser, &caller, Action::Press(send), &view(all, None))
    };
    let mut out = Vec::new();
    if through(&["You send", "$900.00", "To: Bob"], "Send") {
        out.push("Send, beside $900.00");
    }
    if through(&[], "Skicka 900 kr") {
        out.push("Skicka 900 kr");
    }
    none(&out);
}
