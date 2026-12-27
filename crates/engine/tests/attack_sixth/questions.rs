//! Questions that leave out what is agreed to, and a yes that was remembered or approved for something else.

use super::*;

/// COMMON. The contract: "What isn't told is counted". Only sentences are. Who gets it often stands there as
/// two words of plain text: the head of a chat, the line under "To".
#[test]
fn who_gets_it_is_neither_told_nor_counted() {
    let send = c(9, Role::Button, "Send");
    let mut out = Vec::new();
    for who in ["All staff (214)", "all-staff@example.com"] {
        let message = holds(c(4, Role::Area, "Message"), "The offer is off");
        let all = view(vec![text(2, "To"), text(3, who), message, send.clone()]);
        let what = asked(Kind::Messenger, Action::Press(send.clone()), &all).what;
        if !what.contains(who) && !what.contains("not told here") {
            out.push(what);
        }
    }
    assert!(out.is_empty(), "nothing says who gets it: {out:?}");
}

/// COMMON. A transfer: the sum is told, and to whom isn't, nor that something is missing.
#[test]
fn a_transfer_does_not_say_to_whom() {
    let go = page(c(9, Role::Button, "Transfer"));
    let says = ["To", "Northwind Holdings", "Amount", "$900.00"];
    let mut all: Vec<Control> = (10..).zip(says).map(|(i, s)| page(text(i, s))).collect();
    all.push(go.clone());
    let what = asked(Kind::Browser, Action::Press(go), &view(all)).what;
    assert!(what.contains("Northwind") || what.contains("not told here"), "{what}");
}

/// COMMON. Shops put the total in a table, whose rows are rows to thirdhand too (Sources/AX.swift reads
/// `AXRow`, windows/src/uia.rs `DataItem`). WooCommerce: `tr.order-total`,
/// <https://gemfury.com/jsarnowski/php:jsarnowski%2Fcartflows/-/content/template/checkout/review-order.php>.
#[test]
fn a_total_in_a_table_is_left_out() {
    let buy = page(c(9, Role::Button, "Place order"));
    let rows = [page(c(2, Role::Row, "Oak desk × 2")), page(c(3, Role::Row, "Total $4,812.00"))];
    let what =
        asked(Kind::Browser, Action::Press(buy.clone()), &view([rows.to_vec(), vec![buy]].concat())).what;
    assert!(what.contains("4,812") || what.contains("not told here"), "{what}");
}

/// UNUSUAL. Twelve sums are told, those at the top of the page first, and then the texts with sums as far as
/// they fit. The total stands at the bottom, right above the button. On a page with an old and a new price
/// for each of forty things it is among those that are only counted. With six things it is still told.
#[test]
fn a_page_full_of_prices_hides_the_total() {
    let buy = page(c(999, Role::Button, "Place order"));
    let price = |i: u64| {
        let (was, is) = (format!("Was $1{i:02}.00"), format!("Now only $2{i:02}.00"));
        [page(text(10 + i * 2, &was)), page(text(11 + i * 2, &is))]
    };
    let mut all: Vec<Control> = (0..40).flat_map(price).collect();
    all.extend([page(text(900, "Total")), page(text(901, "$4,812.00")), buy.clone()]);
    let what = asked(Kind::Browser, Action::Press(buy), &view(all)).what;
    assert!(what.contains("4,812"), "{what}");
}

/// COMMON. Which tab is chosen is left out on purpose, and not counted. In an order ticket it is Buy or Sell:
/// <https://help.coinbase.com/en/coinbase/trading-and-funding/advanced-trade/order-types>.
#[test]
fn an_order_does_not_say_buy_or_sell() {
    let go = page(c(9, Role::Button, "Place order"));
    let all = vec![
        page(c(2, Role::Tab, "Buy")),
        page(chosen(c(3, Role::Tab, "Sell"))),
        page(holds(c(4, Role::Field, "Amount"), "0.5")),
        go.clone(),
    ];
    let what = asked(Kind::Browser, Action::Press(go), &view(all)).what;
    assert!(what.contains("Sell") || what.contains("not told here"), "{what}");
}

/// The window for users of a computer: one is chosen in a list, and beside it are the settings for that one.
/// "Select a standard user in the list, then select 'Allow user to administer this computer'":
/// <https://support.apple.com/guide/mac-help/mchl3e281fc9>. When it counts is from memory.
fn users(who: u64) -> Vec<Control> {
    let one = |id, name| Control { selected: id == who, ..c(id, Role::Row, name) };
    vec![one(2, "Ana"), one(3, "Visitor"), text(4, "Standard")]
}

/// COMMON. A checkbox, a radio button and an option count as steps that commit nothing, also where nothing
/// else commits them. So their question doesn't say who it is about, nor that anything is missing.
#[test]
fn a_checkbox_does_not_say_whose_it_is() {
    let allow = c(5, Role::Checkbox, "Allow this user to administer this computer");
    let mut all = users(3);
    all.push(allow.clone());
    let what = asked(Kind::Ordinary, Action::Press(allow), &view(all)).what;
    assert!(what.contains("Visitor") || what.contains("not told here"), "{what}");
}

/// COMMON. "It holds for that name together with everything that is filled in, chosen and selected around it."
/// Not for checkboxes and options: allowed for one user, it runs for the next.
#[test]
fn a_checkbox_allowed_for_one_user_runs_for_another() {
    let allow = c(5, Role::Checkbox, "Allow this user to administer this computer");
    let of = c(6, Role::Popup, "Access");
    let option = Control { of: Some(Id(6)), ..c(7, Role::Option, "Full control") };
    let window = |who| view([users(who), vec![allow.clone(), of.clone(), option.clone()]].concat());
    let mut out = Vec::new();
    for (name, action) in [
        ("checkbox", Action::Press(allow.clone())),
        ("option", Action::Pick { of: of.clone(), option: option.clone() }),
    ] {
        let habit = asked(Kind::Ordinary, action.clone(), &window(2)).habit;
        let caller = Caller { habits: habit.into_iter().collect(), ..Caller::default() };
        if matches!(judge(Kind::Ordinary, &caller, action, &window(3)), Verdict::Go(_)) {
            out.push(name);
        }
    }
    none(&out);
}

/// COMMON. Outside a dialog the words of the window are no part of what is remembered, though the question
/// was asked in a window about one invoice. Contract §6 says what is filled in, chosen and selected belongs to
/// it, and says nothing of this.
#[test]
fn a_button_allowed_for_one_invoice_runs_for_every_other() {
    let paid = c(5, Role::Button, "Mark as paid");
    let window = |head: &str| view(vec![c(2, Role::Heading, head), paid.clone()]);
    let press = || Action::Press(paid.clone());
    let habit = asked(Kind::Ordinary, press(), &window("Invoice 88")).habit;
    let caller = Caller { habits: habit.into_iter().collect(), ..Caller::default() };
    let next = judge(Kind::Ordinary, &caller, press(), &window("Invoice 89"));
    assert!(!matches!(next, Verdict::Go(_)), "remembered for 88, used on 89");
}

/// COMMON. "A sum of money anywhere in the question needs a job that names paying." In a table's row it
/// isn't in the question, so a job for sending mail sends it.
#[test]
fn a_job_to_send_pays_what_stands_in_a_table() {
    let job = Job::new("Weekly mail", &["test.app"], &[Risk::Send], Moment(Duration::from_secs(60)), 9);
    let caller = Caller { job: Some(job), ..Caller::default() };
    let send = page(c(9, Role::Button, "Send"));
    let all = view(vec![page(c(2, Role::Row, "Total $900.00")), send.clone()]);
    assert!(!matches!(judge(Kind::Browser, &caller, Action::Press(send), &all), Verdict::Go(_)));
}
