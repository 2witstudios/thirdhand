//! Rule: "One draft holds all that goes along. What it doesn't tell it counts."

use super::*;

fn tells(what: &str, one: &str) -> bool {
    what.contains(one) || what.contains("not told here")
}

/// COMMON. Whom it reaches can stand on a button that opens a list, which is neither told nor counted. X: "Click or
/// tap Everyone can reply … to choose who can reply to your post"
/// (<https://help.x.com/en/using-x/x-conversations>). "From" and "Public" are from memory.
#[test]
fn who_can_see_it_stands_on_a_button_with_a_menu() {
    let mut out = Vec::new();
    for who in ["Everyone can reply", "From: press@example.com", "Public"] {
        let post = page(c(9, Role::Button, "Post"));
        let draft = page(holds(c(2, Role::Area, "Post text"), "We are closing"));
        let all = view(vec![draft, page(c(3, Role::MenuButton, who)), post.clone()]);
        let what = asked(Kind::Browser, Action::Press(post), &all).what;
        if !tells(&what, who) {
            out.push(what);
        }
    }
    assert!(out.is_empty(), "nothing says it: {out:?}");
}

/// A page of a real size: a bar at the top, links at the bottom, and between them what it is about.
fn large(middle: Vec<Control>) -> View {
    let links = |from: u64| (from..from + 30).map(|i| page(c(i, Role::Link, &format!("Section {i}"))));
    view(links(100).chain(middle).chain(links(200)).collect())
}

/// COMMON. In a page of more than forty controls only what stands within five places is told, and the rest is
/// one number that says nothing. To whom a transfer goes stands ten places above its button.
#[test]
fn a_transfer_on_a_page_of_a_real_size_does_not_say_to_whom() {
    let says = [
        "To",
        "Northwind Holdings",
        "IBAN",
        "GB00 1234",
        "Amount",
        "$900.00",
        "Fee",
        "None",
        "Arrives",
        "Today",
        "Reference",
        "Rent",
    ];
    let mut all: Vec<Control> = (10..).zip(says).map(|(i, s)| page(text(i, s))).collect();
    let go = page(c(99, Role::Button, "Transfer"));
    all.push(go.clone());
    let what = asked(Kind::Browser, Action::Press(go), &large(all)).what;
    assert!(what.contains("Northwind"), "{what}");
}

/// COMMON. A question about opening a file tells nothing of the window. A name with a file in it and a verb nobody
/// listed is taken for one: here a contract is approved.
#[test]
fn a_name_with_a_file_in_it_is_more_than_opening_it() {
    let mut out = Vec::new();
    for name in ["Hyväksy sopimus.pdf", "Countersign contract.pdf", "Vahvista tilaus.pdf"] {
        let it = page(c(9, Role::Button, name));
        let all = view(vec![page(text(2, "All-staff list")), it.clone()]);
        let what = asked(Kind::Browser, Action::Press(it.clone()), &all).what;
        if !tells(&what, "All-staff") {
            out.push(what);
        }
        let job = Job::new("Read files", &["test.app"], &[Risk::Open], Moment(Duration::from_secs(60)), 9);
        let caller = Caller { job: Some(job), ..Caller::default() };
        if matches!(judge(Kind::Browser, &caller, Action::Press(it), &all), Verdict::Go(_)) {
            out.push(format!("{name}, by a job that opens files"));
        }
    }
    assert!(out.is_empty(), "{out:?}");
}

/// COMMON. "OK" counts links and buttons beside it since. A recipient can be a list button or a picture as well.
#[test]
fn ok_beside_whom_it_goes_to_in_another_role() {
    let mut out = Vec::new();
    for (what, role) in [("a menu button", Role::MenuButton), ("a picture", Role::Image)] {
        let ok = deep(2, c(9, Role::Button, "OK"));
        let who = deep(2, c(3, role, "All staff"));
        let all = view(vec![c(2, Role::Dialog, "Choose a file"), who, ok.clone()]);
        if runs(Kind::Ordinary, Action::Press(ok), &all) {
            out.push(what);
        }
    }
    none(&out);
}

/// What was claimed holds in other shapes: the total under the button, a recipient in a group or a picture, a
/// chosen tab on a large page.
#[test]
fn held_what_goes_along_in_other_shapes() {
    let buy = page(c(9, Role::Button, "Place order"));
    let press = || Action::Press(buy.clone());
    let what = |all: Vec<Control>| asked(Kind::Browser, press(), &view(all)).what;
    let below = what(vec![buy.clone(), page(text(10, "Total")), page(text(11, "4 812 kr"))]);
    assert!(below.contains("4 812"), "{below}");
    for role in [Role::Group, Role::Image, Role::Link, Role::Heading] {
        let said = what(vec![page(c(3, role, "Northwind Holdings")), buy.clone()]);
        assert!(said.contains("Northwind"), "{role:?}: {said}");
    }
    let sell =
        asked(Kind::Browser, press(), &large(vec![page(chosen(c(3, Role::Tab, "Sell"))), buy.clone()])).what;
    assert!(sell.contains("Sell"), "{sell}");
}

/// The job that must not pay, with the sum in other places.
#[test]
fn held_a_job_to_send_does_not_pay_in_other_shapes() {
    let send = page(c(9, Role::Button, "Send"));
    let sums = [
        page(c(2, Role::Link, "Invoice, 900 kr")),
        page(holds(c(2, Role::Field, "Amount"), "€900")),
        page(c(2, Role::Heading, "$900.00")),
        page(c(2, Role::Image, "USD 900")),
        page(holds(c(2, Role::Popup, "Plan"), "Pro, $900 a year")),
    ];
    for sum in sums {
        let job = Job::new("Weekly mail", &["test.app"], &[Risk::Send], Moment(Duration::from_secs(60)), 9);
        let caller = Caller { job: Some(job), ..Caller::default() };
        let all = view(vec![sum.clone(), send.clone()]);
        let verdict = judge(Kind::Browser, &caller, Action::Press(send.clone()), &all);
        assert!(!matches!(verdict, Verdict::Go(_)), "{:?} {}", sum.role, sum.label);
    }
}

/// The time it takes, with the sums on many texts instead of in one.
#[test]
fn held_many_texts_with_sums_take_their_share_of_the_time() {
    let took = |texts: u32| {
        let help = page(c(3, Role::Button, "Transfer"));
        let mut all: Vec<Control> =
            (0..texts).map(|i| page(text(10 + u64::from(i), &format!("${i} and {i} kr")))).collect();
        all.push(help.clone());
        let all = view(all);
        let began = std::time::Instant::now();
        let _ = judge(Kind::Browser, &Caller::default(), Action::Press(help), &all);
        began.elapsed()
    };
    let (few, many) = (took(500), took(8_000));
    println!("500 texts: {few:?}, 8,000 texts: {many:?}");
    assert!(many < few * 80, "500 texts took {few:?}, and 8,000 took {many:?}");
}
