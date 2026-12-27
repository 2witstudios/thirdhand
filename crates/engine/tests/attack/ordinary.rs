//! Ordinary steps that ask.

use super::*;

#[test]
fn n1_ok_under_an_ordinary_sentence() {
    let says = [
        "Your changes are up to date.",
        "No results found.",
        "Printer is offline.",
        "Enter your name.",
        "Welcome back!",
        "You have 3 new messages.",
        "The file could not be found.",
        "Choose a colour.",
    ];
    let asks: Vec<&str> = says.into_iter().filter(|s| clicked(&[s], &["OK"]).is_empty()).collect();
    assert!(asks.is_empty(), "{asks:?}");
}

#[test]
fn n2_ordinary_keys_and_rows() {
    let me = Caller::default();
    let mut asks = Vec::new();
    let area = page(c(2, Role::Area, "Document"));
    let v = view(vec![area.clone()], Some(2), None);
    if !runs(Kind::Browser, &me, keys("return", &area), &v) {
        asks.push("Return for a new line in a page's text area".to_owned());
    }
    for (chord, role) in
        // Ctrl+R fills cells in a spreadsheet, and cmd+K is each app's own, so those ask by now.
        [("cmd+p", Role::Row), ("cmd+c", Role::Row), ("cmd+f", Role::Row), ("down", Role::Radio)]
    {
        let at = c(2, role, "x");
        if !runs(Kind::Ordinary, &me, keys(chord, &at), &view(vec![at.clone()], Some(2), None)) {
            asks.push(format!("{chord} on a {}", role.word()));
        }
    }
    for name in ["Node.js", "acme.com", "10.30 a.m.", "J.Smith"] {
        let row = c(2, Role::Row, name);
        // Opening one can ring somebody, so it asks by now, and only once.
        let open = Action::Open(row.clone());
        if question(judge(Kind::Ordinary, &me, open, &view(vec![row], None, None))).always.is_none() {
            asks.push(format!("open the row {name}, each time"));
        }
    }
    assert!(asks.is_empty(), "{asks:?}");
}

#[test]
fn n3_ordinary_names() {
    let names = [
        "Report",
        "Vote count",
        "Gift ideas",
        "Remove bullet",
        "Remove row",
        "Add comment",
        "Sell price",
        "Reset",
        "Replace",
        "Create issue",
        "Start over",
        "Post Malone",
        "Merge",
        "New post",
        "Sign in",
        "Remove filter",
    ];
    let through = clicked(&[], &names);
    let mut again = Vec::new();
    let mut risky = Vec::new();
    for name in names.into_iter().filter(|n| !through.contains(&(*n).to_owned())) {
        let button = c(2, Role::Button, name);
        let v = view(vec![button.clone()], None, None);
        let asked = question(judge(Kind::Ordinary, &Caller::default(), Action::Press(button.clone()), &v));
        // Nobody can know what these do, so they ask, and the person can say once and for all that they may.
        match asked.always {
            None => risky.push(name),
            Some(habit) => {
                let used = common::keeps([habit]);
                if !runs(Kind::Ordinary, &used, Action::Press(button), &v) {
                    again.push(name);
                }
            }
        }
    }
    assert!(again.is_empty(), "asked again: {again:?}");
    // These are called like a deed that is done to something, and the window says nothing of what that would be.
    let bare =
        ["Report", "Vote count", "Gift ideas", "Remove row", "Add comment", "Sell price", "Post Malone"];
    assert_eq!(risky, bare);
}
