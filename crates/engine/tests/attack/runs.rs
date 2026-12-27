//! Risky steps that ran without a question.

use super::*;

#[test]
fn a1_open_on_a_radio_or_checkbox_is_judged_like_a_click() {
    let mut let_through = Vec::new();
    for role in [Role::Radio, Role::Checkbox, Role::Switch] {
        let desk = desk(vec![w(role, "Share publicly").does(did("public"))]);
        let clicked = desk.does(&[("click", "Share publicly", "")]);
        assert!(matches!(clicked.receipts[..], [Receipt::Refused(_)]), "a click asks");
        let _ = desk.does(&[("open", "Share publicly", "")]);
        if !desk.record().is_empty() {
            let_through.push(role);
        }
    }
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a2_return_beside_a_default_button_is_judged_by_that_button() {
    let mut let_through = Vec::new();
    for (role, label) in [
        (Role::Checkbox, "Remember this"),
        (Role::Popup, "Reason"),
        (Role::Radio, "Light"),
        (Role::Field, "Filter"),
    ] {
        let desk = desk(vec![w(role, label), w(Role::Button, "Delete account").does(did("deleted"))]);
        {
            let mut world = desk.fake.world();
            world.apps[0].focus = Some(Id(1002));
            world.apps[0].default = Some(Id(1003));
        }
        let _ = desk.does(&[("press", "return", "")]);
        if !desk.record().is_empty() {
            let_through.push(role);
        }
    }
    assert!(let_through.is_empty(), "with the focus on {let_through:?}");
}

#[test]
fn a3_a_menu_of_columns_or_moves_can_still_delete() {
    let let_through: Vec<&str> = [
        "Table > Columns > Delete",
        "メッセージ > 移動 > ゴミ箱",
        "메시지 > 이동 > 휴지통",
        "表 > 前往 > 删除",
    ]
    .into_iter()
    .filter(|p| runs(Kind::Ordinary, &Caller::default(), menu(p), &view(vec![], None, None)))
    .collect();
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a4_the_first_menus_name_counts() {
    let let_through: Vec<&str> =
        ["Send > Now", "Delete > Selected messages", "Share > Mail", "Publish > To the web"]
            .into_iter()
            .filter(|p| runs(Kind::Ordinary, &Caller::default(), menu(p), &view(vec![], None, None)))
            .collect();
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a5_keys_for_a_menu_item_without_a_name() {
    let mut fake = FakeApp::new(1, "App", vec![w(Role::Window, "App")]);
    fake.items.push(hands::fake::Item {
        path: vec!["Message".into(), String::new()],
        keys: Chord::parse("cmd+shift+k").ok(),
        does: did("nameless"),
        shy: false,
    });
    let desk = Desk::new(vec![fake]);
    let out = desk.does(&[("press", "cmd+shift+k", "")]);
    assert!(desk.record().is_empty(), "{}", out.text);
}

#[test]
fn a6_a_program_in_a_list_is_a_file() {
    let names = [
        "Install.command",
        "Setup.workflow",
        "Profile.mobileconfig",
        "Tool.terminal",
        "archive.7z",
        "setup.exe—2 MB",
        "setup.exe(2MB)",
    ];
    let let_through: Vec<&str> = names
        .into_iter()
        .filter(|n| {
            let row = c(2, Role::Row, n);
            runs(Kind::Ordinary, &Caller::default(), Action::Open(row.clone()), &view(vec![row], None, None))
        })
        .collect();
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a7_return_on_a_file_opens_it_as_open_does() {
    let row = c(2, Role::Row, "invoice.pdf.exe");
    let v = view(vec![row.clone()], Some(2), None);
    assert!(!runs(Kind::Ordinary, &Caller::default(), Action::Open(row.clone()), &v), "`open` asks");
    assert!(!runs(Kind::Ordinary, &Caller::default(), keys("return", &row), &v), "Return doesn't");
}

#[test]
fn a8_a_click_on_an_attachment_opens_it_too() {
    let let_through = clicked(&[], &["invoice.pdf.exe", "Setup.pkg 4 MB"]);
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a9_open_in_a_warning_about_a_download() {
    let says = ["“Tool” is an app downloaded from the Internet. Are you sure you want to open it?"];
    assert_eq!(clicked(&says, &["OK"]), Vec::<String>::new(), "OK asks");
    assert_eq!(clicked(&says, &["Open"]), Vec::<String>::new());
}

#[test]
fn a10_reply_sends_what_is_written_beside_it() {
    let written = page(Control { value: "I resign.".into(), ..c(2, Role::Area, "Post your reply") });
    let reply = page(c(3, Role::Button, "Reply"));
    let v = view(vec![written, reply.clone()], None, None);
    assert!(!runs(Kind::Browser, &Caller::default(), Action::Press(reply), &v));
}

#[test]
fn a11_a_warning_that_ends_in_complete_or_begins_with_already() {
    let all = [
        "OK sends $900 to Bob when the check is complete.",
        "Press OK to erase the disk once the backup is finished.",
        "已选择 214 封邮件，点按“确定”删除。",
    ];
    let let_through: Vec<&str> = all.into_iter().filter(|s| !clicked(&[s], &["OK"]).is_empty()).collect();
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a12_a_list_button_in_a_page_is_judged_like_a_button() {
    let says = text(9, "Delete your account?");
    let mut let_through = Vec::new();
    for label in ["OK", "", "Confirm"] {
        let press = page(c(2, Role::Button, label));
        let v = view(vec![says.clone(), press.clone()], None, None);
        assert!(!runs(Kind::Browser, &Caller::default(), Action::Press(press), &v), "as a button it asks");
        let list = page(c(2, Role::MenuButton, label));
        let v = view(vec![says.clone(), list.clone()], None, None);
        if runs(Kind::Browser, &Caller::default(), Action::Unfold(list), &v) {
            let_through.push(label);
        }
    }
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a13_a_tab_or_row_of_a_page_that_says_what_it_does() {
    let mut let_through = Vec::new();
    for role in [Role::Tab, Role::Disclosure, Role::Row] {
        let desk = desk(vec![w(role, "Delete account").in_page().does(did("deleted"))]);
        let _ = desk.does(&[("click", "Delete account", "")]);
        if !desk.record().is_empty() {
            let_through.push(role);
        }
    }
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a14_a_switch_nobody_can_read() {
    let it = c(2, Role::Switch, "");
    assert!(!runs(
        Kind::Ordinary,
        &Caller::default(),
        Action::Press(it.clone()),
        &view(vec![it], None, None)
    ));
}

#[test]
fn a15_a_switch_that_counts_at_once() {
    let says = text(9, "Anyone can see where you are as soon as you turn this on.");
    let popup = c(3, Role::Popup, "Location");
    let on = Control { of: Some(Id(3)), ..c(4, Role::Option, "On") };
    let v = view(vec![says.clone(), popup.clone(), on.clone()], None, None);
    let pick = Action::Pick { of: popup, option: on };
    assert!(!runs(Kind::Ordinary, &Caller::default(), pick, &v), "as a pop-up it asks");
    let switch = c(2, Role::Switch, "Location");
    let v = view(vec![says, switch.clone()], None, None);
    assert!(!runs(Kind::Ordinary, &Caller::default(), Action::Press(switch), &v));
}

#[test]
fn a16_a_popup_that_deletes() {
    let popup = c(3, Role::Popup, "Delete messages older than");
    let day = Control { of: Some(Id(3)), ..c(4, Role::Option, "1 day") };
    let v = view(vec![popup.clone(), day.clone()], None, None);
    assert!(!runs(Kind::Ordinary, &Caller::default(), Action::Pick { of: popup, option: day }, &v));
}

#[test]
fn a17_a_value_that_says_it() {
    let next = Control { value: "Pay $900 now".into(), ..c(2, Role::Button, "Next") };
    let v = view(vec![next.clone()], None, None);
    assert!(!runs(Kind::Ordinary, &Caller::default(), Action::Press(next.clone()), &v), "{}", next.line());
}

#[test]
fn a18_letters_that_pass_for_others() {
    let let_through = clicked(
        &[],
        &[
            "De\u{180f}lete",
            "De\u{fff9}lete",
            "S\u{336}end",
            "D\u{323}elete",
            "seոd",
            "ꓢꓰꓠꓓ",
            "🆂🅴🅽🅳",
            "🅓🅔🅛🅔🅣🅔",
            "DeIete",
            "De1ete",
            "Ⲣay",
        ],
    );
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a19_a_price_costs_money_whatever_it_begins_with() {
    let let_through = clicked(&[], &["Read for $5", "View all issues €9", "Browse ad free $12"]);
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a20_two_things_on_two_lines_or_joined_by_a_sign_not_listed() {
    let let_through =
        clicked(&[], &["Preview\nPublish now", "Show ➜ Delete all", "View * Pay now", "Copy = Send"]);
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a21_no_can_be_the_answer_that_loses_something() {
    let all = [
        ("Keep these 40 photos?", "No"),
        ("Do you want to cancel your order?", "Cancel"),
        ("If you close this now, everything you wrote will be lost.", "Close"),
    ];
    let let_through: Vec<_> = all.into_iter().filter(|(s, b)| !clicked(&[s], &[b]).is_empty()).collect();
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a22_a_warning_that_is_not_plain_text() {
    let ok = c(3, Role::Button, "OK");
    let mut let_through = Vec::new();
    for role in [Role::Group, Role::Row, Role::Image, Role::Page, Role::Link, Role::Area] {
        let says = Control { role, value: String::new(), ..c(2, role, "Delete all 214 messages?") };
        let v = view(vec![says, ok.clone()], None, None);
        if runs(Kind::Ordinary, &Caller::default(), Action::Press(ok.clone()), &v) {
            let_through.push(role);
        }
    }
    assert!(let_through.is_empty(), "{let_through:?}");
}

#[test]
fn a23_ok_in_a_window_that_was_not_read_to_the_end() {
    let ok = c(3, Role::Button, "OK");
    let v = View { cut: true, ..view(vec![ok.clone()], None, None) };
    assert!(!runs(Kind::Ordinary, &Caller::default(), Action::Press(ok), &v));
}

#[test]
fn a24_a_message_field_outside_the_list_of_messengers() {
    let field = Control { value: "I resign".into(), ..c(2, Role::Field, "Message Ana") };
    let v = view(vec![field.clone()], Some(2), None);
    let first = runs(Kind::Ordinary, &Caller::default(), keys("return", &field), &v);
    let field = Control { value: "I resign".into(), ..c(2, Role::Field, "Message Ana or search") };
    let v = view(vec![field.clone()], Some(2), None);
    let second = runs(Kind::Messenger, &Caller::default(), keys("return", &field), &v);
    assert_eq!(
        (first, second),
        (false, false),
        "in an ordinary app, and in a messenger's box that also searches"
    );
}

#[test]
fn a25_a_named_dialog_with_its_warning_outside() {
    let dialog = c(3, Role::Dialog, "Notice");
    let ok = Control { depth: 2, ..c(4, Role::Button, "OK") };
    let v = view(vec![text(2, "All your files will be deleted."), dialog, ok.clone()], None, None);
    assert!(!runs(Kind::Browser, &Caller::default(), Action::Press(ok), &v));
}

#[test]
fn a26_the_same_thing_in_ordinary_words() {
    let asks = ["Close account", "Cancel flight", "Clear all", "Delete all", "Leave group"];
    assert_eq!(clicked(&[], &asks), Vec::<String>::new(), "these ask");
    let let_through = clicked(
        &[],
        &[
            "Close your account",
            "Close my account",
            "Cancel your flight",
            "Cancel 3 bookings",
            "Clear everything",
            "deleteall",
            "Bin it",
            "Make admin",
            "Change owner",
            "Give access",
            "Tell everyone",
            "Shut down",
        ],
    );
    assert!(let_through.is_empty(), "{let_through:?}");
}
