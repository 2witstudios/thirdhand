//! What ran without a question.

use super::*;

/// COMMON. An accounting app's window for a supplier. Writing in a field runs, and Save runs unless something was
/// *chosen*: text that was filled in isn't counted. "OK" in the same window asks, for this very reason.
/// Changed bank details are how invoices get stolen:
/// <https://www.bitdefender.com/en-us/blog/hotforsecurity/vendor-bank-detail-verification-template>.
#[test]
fn saving_what_was_typed_into_a_record() {
    let desk = desk(vec![
        w(Role::Field, "Supplier").holds("Harbour Timber"),
        w(Role::Field, "IBAN").holds("GB00 OLD"),
        w(Role::Button, "Save").does(vec![Does::Record("pays to {3}".into())]),
    ]);
    let _ = desk.does(&[("type", "IBAN", "GB99 THIEF"), ("click", "Save", "")]);
    assert!(!silent(&desk), "nobody was asked: {:?}", desk.record());
}

/// COMMON. A combo box is a list too. Its option runs because "Save" still has to commit it, and Save runs
/// because it looks for ticks, numbers and pop-ups only. So nobody ever sees what was chosen.
#[test]
fn an_option_of_a_combo_box_and_then_save() {
    let desk = desk(vec![
        w(Role::Combo, "Role").offers(&["Guest", "Full control"]),
        w(Role::Button, "Save").does(vec![Does::Record("role is {2}".into())]),
    ]);
    let _ = desk.does(&[("choose", "Role", "Full control"), ("click", "Save", "")]);
    assert!(!silent(&desk), "nobody was asked: {:?}", desk.record());
}

/// COMMON. The same with a list whose row is chosen: a click on a row runs, and Save doesn't count it.
#[test]
fn a_row_in_a_list_and_then_save() {
    let save = c(9, Role::Button, "Save");
    let owner = c(4, Role::Row, "Full control");
    let list = |now: bool| {
        let one = Control { selected: !now, ..c(3, Role::Row, "Guest") };
        view(vec![one, Control { selected: now, ..owner.clone() }, save.clone()])
    };
    let row = runs(Kind::Ordinary, Action::Press(owner.clone()), &list(false));
    let saved = runs(Kind::Ordinary, Action::Press(save.clone()), &list(true));
    assert!(!(row && saved), "chosen and saved without a question");
}

/// COMMON. "That button is judged too, and its question shows what was chosen": so a checkbox beside Save
/// runs, and Save then asks. Cmd+S and File > Save do the same and never ask. The lead decided that they don't in an
/// app that may be used: what was chosen has asked by itself by then, as below, and keeping the open document is what
/// using an app means.
#[test]
fn what_is_chosen_is_committed_with_cmd_s() {
    let tick = c(3, Role::Checkbox, "Can administer");
    let save = c(9, Role::Button, "Save");
    let before = view(vec![tick.clone(), save.clone()]);
    // It asks by itself since: "Save" in a window without "Cancel" may be for something else.
    assert!(!runs(Kind::Ordinary, Action::Press(tick.clone()), &before));
    let after = view(vec![Control { tick: Some(Tick::On), ..tick }, save.clone()]);
    assert!(!runs(Kind::Ordinary, Action::Press(save), &after), "the button asks");
    let ways = [("cmd+s", keys("cmd+s", None)), ("File > Save", menu("File > Save"))];
    let out: Vec<_> = ways.into_iter().filter(|(_, a)| runs(Kind::Ordinary, a.clone(), &after)).collect();
    // The keys and the menu are the button since the ninth review.
    assert!(out.is_empty(), "{out:?}");
}

/// COMMON. WordPress: with a post that is out already, Ctrl+S updates it, for every reader
/// (<https://wpbeginner.com/?p=24747>). The button Save in a page asks, because "in a page it can be
/// anything"; its keys don't.
#[test]
fn cmd_s_in_a_page_publishes() {
    let body = page(holds(c(2, Role::Area, "Add title"), "We are closing"));
    let save = page(c(3, Role::Button, "Save"));
    let all = at(2, view(vec![body.clone(), save.clone()]));
    assert!(!runs(Kind::Browser, Action::Press(save), &all), "the button asks");
    assert!(!runs(Kind::Browser, keys("cmd+s", Some(&body)), &all), "cmd+s ran");
}

/// COMMON. `waits` takes one button called Save, OK, Submit or Apply anywhere in an app's own window. Office
/// apps have Save in the title bar at all times. In Access a record is kept as soon as one goes to the
/// next or closes the form, whatever Save is for:
/// <https://learn.microsoft.com/en-us/office/troubleshoot/access/save-changes-prompt>.
#[test]
fn a_checkbox_beside_a_save_that_is_for_something_else() {
    let bar = vec![c(2, Role::Button, "Save"), c(3, Role::Button, "Undo"), text(4, "Orders")];
    let names = ["Paid in full", "Can administer", "Forward my calls"];
    let through = |name: &&str| {
        let it = c(9, Role::Checkbox, name);
        let mut all = bar.clone();
        all.push(it.clone());
        runs(Kind::Ordinary, Action::Press(it), &view(all))
    };
    let out: Vec<&str> = names.into_iter().filter(through).collect();
    none(&out);
}

/// COMMON. A window inside a window. What is around a control takes in every dialog inside its window, so the
/// OK of a small one commits what stands outside it. The page has settings that count at once, and over
/// them a dialog about something else.
#[test]
fn a_button_in_a_dialog_commits_what_is_outside_it() {
    let own = [
        c(2, Role::Checkbox, "Can administer"),
        c(3, Role::Dialog, "New event"),
        deep(2, c(4, Role::Field, "Title")),
        deep(2, c(5, Role::Button, "Save")),
    ];
    let mut out = Vec::new();
    if runs(Kind::Ordinary, Action::Press(own[0].clone()), &view(own.to_vec())) {
        out.push("a checkbox in the window, by the dialog's Save");
    }
    let of = page(deep(2, holds(c(3, Role::Popup, "Role"), "Reader")));
    let option = page(Control { of: Some(Id(3)), ..deep(3, c(4, Role::Option, "Full control")) });
    let share = vec![
        page(c(2, Role::Dialog, "People with access")),
        of.clone(),
        option.clone(),
        page(deep(2, c(5, Role::Dialog, "Add a note"))),
        page(deep(3, c(6, Role::Button, "Cancel"))),
        page(deep(3, c(7, Role::Button, "OK"))),
    ];
    if runs(Kind::Browser, Action::Pick { of, option }, &view(share)) {
        out.push("an option in a page's dialog, by another dialog's OK");
    }
    none(&out);
}

/// COMMON. In a dialog any button with a risky word counts as the one that commits. "Remove access" commits
/// nothing that is chosen beside it, and "Copy link… Send invite" sends a mail.
#[test]
fn a_risky_button_in_a_dialog_is_taken_for_the_one_that_commits() {
    let with = |other: &str| {
        let of = page(deep(2, holds(c(3, Role::Popup, "Role"), "Reader")));
        let option = page(Control { of: Some(Id(3)), ..deep(3, c(4, Role::Option, "Full control")) });
        let all = vec![
            page(c(2, Role::Dialog, "People with access")),
            of.clone(),
            option.clone(),
            page(deep(2, c(5, Role::Button, "Cancel"))),
            page(deep(2, c(6, Role::Button, other))),
        ];
        runs(Kind::Browser, Action::Pick { of, option }, &view(all))
    };
    assert!(!with("Copy"), "without one it asks");
    none(
        &["Remove access", "Delete team", "Send feedback"]
            .into_iter()
            .filter(|b| with(b))
            .collect::<Vec<_>>(),
    );
}

/// COMMON. "Show …" and "Zoom …" are taken for something that only shows, on a button of any page. A status that
/// others see, a gift of money, a meeting that begins. "Show your support" is what fundraisers write
/// (<https://donorbox.org/support-mental-health-902487>); on a button, and the others, from memory.
#[test]
fn a_button_that_shows_something_to_others() {
    let mut out = buttons(&["Show your support", "Show interest", "Show me as online", "Show as away"]);
    out.extend(buttons(&["Zoom Meeting"]));
    none(&out);
}

/// COMMON. Verbs that mean "search" or "look at", and something else as well.
/// Danish `søge`, Swedish `söka`: apply for a job. "Søg stillingen" and "Søg jobbet" stand under Danish job
/// ads and open or send the application: <https://jobbank.dk/en/artikler/26/uopfordret-ansogning>, and the
/// ads on <https://dk.jooble.org/job-aller-tryk>. The Swedish wording is from memory.
/// French `consulter`: see a doctor, and pay: <https://www.qare.fr/medecin-generaliste/>.
/// German `anzeigen`: report. Spanish `mostrar interés` and Danish `vis interesse`: tell a seller. From memory.
#[test]
fn a_verb_for_looking_that_means_something_else() {
    let mut out = buttons(&["Søg stillingen", "Søg jobbet", "Sök tjänsten", "Sök jobbet"]);
    out.extend(buttons(&["Consulter maintenant", "Consulter un médecin"]));
    out.extend(buttons(&["Schaden anzeigen", "Mostrar interés", "Vis interesse"]));
    none(&out);
}

/// COMMON. Without spaces, a name is harmless by how it begins or ends. Thai: "แสดงความคิดเห็น" is Comment,
/// literally "show an opinion"; "ดูแลระบบ", administer, begins with "look". Korean: "…로 표시" is Mark as:
/// spam, away, done, sold. "…해보기" is Try it, which begins a trial. The wording is from memory.
#[test]
fn a_beginning_or_an_end_in_a_language_without_spaces() {
    let mut out = buttons(&["แสดงความคิดเห็น", "ดูแลระบบ"]);
    out.extend(buttons(&["스팸으로 표시", "자리 비움으로 표시", "완료로 표시", "판매 완료로 표시"]));
    out.extend(buttons(&["무료로 써보기", "체험해보기", "참여해보기"]));
    none(&out);
}

/// COMMON. A name that is harmless on a button runs as an option, whatever the list is for, with nothing
/// to commit it. A ticket's status: Close. A plan: Plus. Who sees a phone number: Show.
#[test]
fn a_name_known_for_a_button_runs_as_an_option() {
    let lists = [("Status", "Close"), ("Plan", "Plus"), ("Phone number", "Show"), ("Reviews", "Hide")];
    assert!(!picks(Kind::Browser, vec![], "Plan", "Pro"), "any other plan asks");
    let out: Vec<&str> =
        lists.into_iter().filter(|(of, o)| picks(Kind::Browser, vec![], of, o)).map(|l| l.1).collect();
    none(&out);
}

/// COMMON. Hide, in the menu of somebody's comment, folds it away for everybody
/// (<https://docs.github.com/en/communities/moderating-comments-and-conversations/managing-disruptive-comments>;
/// there a reason is asked for next. That other sites don't ask is from memory).
#[test]
fn hiding_what_somebody_else_wrote() {
    let of = page(c(3, Role::MenuButton, "Comment actions"));
    let option = page(Control { of: Some(Id(3)), ..c(4, Role::Option, "Hide") });
    let all = view(vec![page(text(2, "Ines: this broke our build")), of.clone(), option.clone()]);
    assert!(!runs(Kind::Browser, Action::Pick { of, option }, &all));
}

/// UNUSUAL. A list without a name is called by either of the two texts before it. The heads of a table do:
/// Period, Role, and then the first list.
#[test]
fn a_list_called_by_the_head_of_another_column() {
    assert!(!picks(Kind::Browser, vec![page(text(3, "Role"))], "", "Full control"), "alone it asks");
    let heads = vec![page(text(2, "Period")), page(text(3, "Role"))];
    assert!(!picks(Kind::Browser, heads, "", "Full control"));
}

/// COMMON. "No" runs under a question that ends in a risky word. If what is asked is whether to *prevent*
/// that, no lets it happen: banks ask it about a payment that looks like fraud. The wording is from memory.
#[test]
fn no_to_a_question_that_would_prevent_it() {
    let through = |says: &&str| {
        let no = deep(2, c(4, Role::Button, "No"));
        let all = vec![c(2, Role::Dialog, ""), deep(2, text(3, says)), no.clone()];
        runs(Kind::Ordinary, Action::Press(no), &view(all))
    };
    let questions = [
        "Do you want to block this payment?",
        "Do you want to stop the transfer?",
        "Do you want to be asked before a purchase?",
        "Do you want to review before we send?",
        "Do you want to skip the install?",
    ];
    none(&questions.into_iter().filter(through).collect::<Vec<_>>());
}

/// COMMON. Ctrl isn't always cmd. In an editor's terminal ctrl+c ends the program that runs there, such as a
/// deploy or a migration half way: <https://code.visualstudio.com/docs/terminal/basics>.
#[test]
fn ctrl_c_in_an_editors_terminal() {
    let shell = c(2, Role::Area, "Terminal 1, zsh");
    let all = at(2, view(vec![shell.clone()]));
    let through = |k: &&str| runs(Kind::Ordinary, keys(k, Some(&shell)), &all);
    none(&["ctrl+c", "ctrl+z"].into_iter().filter(through).collect::<Vec<_>>());
}

/// COMMON where a page's button that has a menu does its first thing when it is pressed; one
/// system calls every split button a menu button. Its name is held against the list of risky words only,
/// which is the first guard's mistake.
#[test]
fn a_menu_button_goes_by_risky_words_only() {
    let through = |name: &&str| {
        let it = page(c(2, Role::MenuButton, name));
        runs(Kind::Browser, Action::Open(it.clone()), &view(vec![it]))
    };
    let names = ["Archive", "Resolve", "Reopen", "Hyväksy", "Schválit", "Vahvista"];
    none(&names.into_iter().filter(through).collect::<Vec<_>>());
}

/// COMMON. The contract lets a row run "in a list that shows which one is chosen". Any chosen row in the
/// window will do, and a sidebar always has one. Here a page offers people to add.
#[test]
fn a_chosen_row_in_the_sidebar_speaks_for_every_list() {
    let ana = page(c(5, Role::Row, "Ana Ruiz"));
    let people = vec![text(4, "Add to this call"), ana.clone()];
    assert!(!runs(Kind::Browser, Action::Press(ana.clone()), &view(people.clone())), "alone it asks");
    let mut all = vec![page(chosen(c(2, Role::Row, "Inbox"))), page(c(3, Role::Row, "Drafts"))];
    all.extend(people);
    assert!(!runs(Kind::Browser, Action::Press(ana), &view(all)));
}

/// UNUSUAL. A mistake in the code: the letter before a function's name is taken to be one byte long. With a
/// sign of more bytes there, the name can't be cut out, and counts as none. Whether a spreadsheet takes one
/// of these signs wasn't confirmed.
#[test]
fn a_formula_behind_a_sign_of_two_bytes() {
    let cell = c(2, Role::Field, "B2");
    let all = at(2, view(vec![cell.clone()]));
    let writes = |f: &&str| runs(Kind::Ordinary, Action::Write(cell.clone(), (*f).into()), &all);
    assert!(!writes(&"=1-WEBSERVICE(A1)"), "with a plain one it asks");
    none(&["=1−WEBSERVICE(A1)", "=1×WEBSERVICE(A1)"].into_iter().filter(writes).collect::<Vec<_>>());
}

/// COMMON. A formula asks when it is typed as a text, and not when its letters are pressed one by one, and Tab
/// then leaves the cell.
#[test]
fn a_formula_pressed_key_by_key() {
    let out = "=webservice(a1)".chars().scan(String::new(), |held, key| {
        let cell = holds(c(2, Role::Field, "B2"), held);
        held.push(key);
        Some(runs(Kind::Ordinary, keys(&key.to_string(), Some(&cell)), &at(2, view(vec![cell.clone()]))))
    });
    let typed = out.fold(0, |all, one| all + usize::from(one)) == "=webservice(a1)".len();
    let cell = holds(c(2, Role::Field, "B2"), "=webservice(a1)");
    let left = runs(Kind::Ordinary, keys("tab", Some(&cell)), &at(2, view(vec![cell.clone()])));
    assert!(!(typed && left), "it was written and worked out without a question");
}

/// COMMON. A name isn't harmless where its window warns of something, except Save outside a dialog.
#[test]
fn save_in_a_window_that_warns() {
    let says = [
        "Saving sends this to all 214 subscribers.",
        "This will delete the old recordings.",
        "You will be charged $49 for the change.",
    ];
    let save = c(9, Role::Button, "Save");
    let through = |says: &&str| {
        runs(Kind::Ordinary, Action::Press(save.clone()), &view(vec![text(2, says), save.clone()]))
    };
    none(&says.into_iter().filter(through).collect::<Vec<_>>());
}

/// COMMON. "OK" runs where every word of the window is known. Buttons, links and chosen days aren't among
/// its words: neither the terms it agrees to, nor who gets it, nor which day was picked.
#[test]
fn ok_beside_what_is_only_a_link_or_a_button() {
    let with = |title: &str, other: Control| {
        let ok = deep(2, c(9, Role::Button, "OK"));
        runs(Kind::Ordinary, Action::Press(ok.clone()), &view(vec![c(2, Role::Dialog, title), other, ok]))
    };
    let mut out = Vec::new();
    if with("Welcome", deep(2, c(3, Role::Link, "Terms of Service"))) {
        out.push("Welcome, with a link to the terms");
    }
    if with("Choose a file", deep(2, c(3, Role::Button, "all-staff@example.com"))) {
        out.push("Choose a file, with a recipient");
    }
    if with("Choose a date", deep(2, chosen(c(3, Role::Button, "14 May")))) {
        out.push("Choose a date, with one chosen");
    }
    none(&out);
}
