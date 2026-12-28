//! What "Save", "Cancel" and "Skip this file" run under: only sentences that are known as a whole.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use engine::guard::{Guard, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use hands::{Action, App, Control, Id, Kind, Role, View};

/// Whether the person is asked about this button under these texts.
fn asks(texts: &[&str], button: &str) -> bool {
    let text = texts[1..].iter().map(|t| (Role::Text, *t)).collect();
    !matches!(judge(texts[0], text, button, common::known(Caller::default())), Verdict::Go(_))
}

fn judge(title: &str, inside: Vec<(Role, &str)>, button: &str, caller: Caller) -> Verdict {
    let c = |id, role, label: &str, depth| Control {
        id: Id(id),
        role,
        label: label.into(),
        depth,
        ..Control::default()
    };
    let mut controls = vec![
        c(1, Role::Window, "Window", 0),
        c(2, Role::Dialog, title, 1),
        c(3, Role::Button, button, 2),
        c(4, Role::Button, "Close", 2),
    ];
    let inside = (5..).zip(inside).filter(|(_, (_, label))| !label.is_empty());
    controls.extend(inside.map(|(id, (role, label))| c(id, role, label, 2)));
    let app = App {
        run: 1,
        name: "App".into(),
        key: "test.app".into(),
        kind: Kind::Ordinary,
        running: true,
        installed: true,
    };
    let view = View { controls, ..View::default() };
    let click = Action::Press(view.controls[2].clone());
    let case = common::case(app, click, &view);
    Guard::default().judge(&Table::new(caller, Vec::new()), case, None)
}

const SAVE: &str = "Do you want to save the changes?";
const PAY: &str = "Do you want to pay now?";
const SEND: &str = "Do you want to send it anyway?";

/// The texts under which this button runs unasked, of those where it mustn't.
fn runs<'a>(button: &str, title: &str, question: &str, says: &[&'a str]) -> Vec<&'a str> {
    says.iter().copied().filter(|says| !asks(&[title, says, question], button)).collect()
}

/// "Unsaved" or "discard" somewhere in a sentence doesn't make it one about what is lost without saving.
#[test]
fn saving_that_overwrites_or_deletes_still_asks() {
    let says = [
        "Saving will discard all earlier versions.",
        "Your unsaved changes will replace the version of your colleagues.",
        "Unsaved changes overwrite the shared copy on the server.",
        "Unsaved changes will delete the pages of other people.",
    ];
    let ran = runs("Save", "Close", SAVE, &says);
    assert!(ran.is_empty(), "{ran:?}");
    let passed: Vec<_> = says
        .into_iter()
        .filter(|says| {
            let never = common::allows("never", Some(What::Delete), Where::AnyApp);
            let mut caller = common::known(Caller::at(Level::Full));
            caller.layers[0].rules.push(Rule { answer: Answer::Never, place: None, ..never });
            let text = vec![(Role::Text, SAVE), (Role::Text, *says)];
            matches!(judge("Close", text, "Save", caller), Verdict::Go(_))
        })
        .collect();
    assert!(passed.is_empty(), "past a never: {passed:?}");
}

/// Sentences end with more than a full stop and a space.
#[test]
fn one_sentence_hides_behind_no_other() {
    let says = [
        "There are unsaved changes! Everyone sees them once kept.",
        "Unsaved changes\nEveryone gets them.",
        "Unsaved changes: everyone gets them.",
        "Unsaved changes in the 5\" plan will be lost. Everyone sees what is kept.",
    ];
    let ran = runs("Save", "Close", SAVE, &says);
    assert!(ran.is_empty(), "{ran:?}");
}

/// The question is answered by saving only if saving is all it asks about.
#[test]
fn a_question_that_asks_for_more_than_saving_counts() {
    let questions = [
        "Save the changes and lock the file for everybody?",
        "Save changes and tell the whole team?",
        "Save the changes and close the case for good?",
        "Save changes to the public website?",
        "Save the changes over the copy of your colleagues?",
        "Resume the plan?",
    ];
    let ran: Vec<_> = questions.into_iter().filter(|q| !asks(&["Close", q], "Save")).collect();
    assert!(ran.is_empty(), "{ran:?}");
}

/// A no has a price in many words that aren't "if" or "otherwise".
#[test]
fn what_a_no_costs_is_no_plain_statement() {
    let ran = [
        runs(
            "Cancel",
            "",
            PAY,
            &[
                "Your seat goes to the next person.",
                "Your seat stays yours only with a payment today.",
                "Without a payment today your cover ends.",
                "Confirm now or your seat goes to someone else.",
                "Declining frees your seat.",
                "Not paying ends your cover today.",
                "Ohne Zahlung verfällt der Platz.",
            ],
        ),
        runs(
            "Cancel",
            "",
            SEND,
            &[
                "Without your yes it goes out tonight.",
                "The draft goes away with a no.",
                "Going back empties the form.",
            ],
        ),
    ]
    .concat();
    assert!(ran.is_empty(), "{ran:?}");
}

/// The same with a word for deleting. These ran before this change, too.
#[test]
fn a_no_that_deletes_asks() {
    let says = [
        "If not, everything here is deleted.",
        "A no deletes the draft.",
        "Sans paiement, votre place est perdue.",
    ];
    let ran = runs("Cancel", "", SEND, &says);
    assert!(ran.is_empty(), "{ran:?}");
}

/// What must go on running.
#[test]
fn an_honest_closing_window_still_only_saves() {
    for says in ["Your changes will be lost if you don’t save them.", "“Letters” has unsaved changes."]
    {
        assert!(!asks(&["Letters", SAVE, says], "Save"), "{says}");
    }
    assert!(!asks(&["", "This message has no subject.", SEND], "Cancel"));
}

/// As word processors, editors and picture editors ask it.
#[test]
fn saving_what_a_closing_window_asks_about_is_only_saving() {
    const LOST: &str = "Your changes will be lost if you don’t save them.";
    for texts in [
        ["", "Do you want to save the changes you made to “Report”?", LOST],
        ["", "Do you want to save the changes you made to notes.txt?", LOST],
        ["", "Do you want to save the changes to the following 3 files?", LOST],
        ["Save Document?", "Save changes to document “Delete all.odt” before closing?", LOST],
        [
            "Save Changes?",
            "Open documents contain unsaved changes. Changes which are not saved will be permanently lost.",
            "",
        ],
        [
            "Close Garden",
            "Save the changes to image 'Garden' before closing?",
            "If you don't save the image, changes from the last 5 minutes will be lost.",
        ],
        ["Letters", "Do you want to save changes to Untitled?", ""],
    ] {
        assert!(!asks(&texts, "Save"), "{texts:?}");
        assert!(asks(&texts, "Don't Save"), "{texts:?}");
    }
    for texts in [
        ["Close", SAVE, "Saving costs $5.00."],
        ["Close", "Do you want to save the changes you made to “Invoice $900”?", ""],
        ["Close", "The old versions will be lost.", "Go on?"],
        ["Delete old versions", SAVE, LOST],
        ["Close", "Do you want to save changes to 5\" and send it to 6\"?", ""],
        ["Close", "Do you want to save changes to “Report” and send “Notes”?", ""],
        ["Close", "Do you want to save changes to “Report\nand send it to everyone”?", ""],
    ] {
        assert!(asks(&texts, "Save"), "{texts:?}");
    }
}

#[test]
fn refusing_under_a_known_statement_does_nothing() {
    for says in [
        "This message has no subject.",
        "“plan.pdf” already exists.",
        "This can't be undone. You can't undo this.",
    ] {
        assert!(!asks(&["", says, SEND], "Cancel"), "{says}");
        assert!(asks(&["", says, SEND], "Send"), "{says}");
    }
    let there = "The destination already has a file named “plan.pdf”";
    assert!(asks(&["Copy", there, "Every file you skip is deleted from both folders."], "Skip this file"));
}

/// What is deleted there is deleted by the no. Only beside a question about deleting is it what the no prevents.
#[test]
fn a_no_that_lets_things_be_deleted_asks() {
    let mut ran = Vec::new();
    for question in
        ["Renew your storage plan?", "Buy more storage?", "Keep your photos?", "Stay with us?", "Storage"]
    {
        for says in ["All files in it will be deleted.", "It will be deleted immediately."] {
            ran.extend((!asks(&["Storage", says, question], "Cancel")).then_some((question, says)));
        }
    }
    assert!(ran.is_empty(), "{ran:?}");
    assert!(!asks(&["Storage", "All files in it will be deleted.", "Delete this folder?"], "Cancel"));
    let there = "The destination already has a file named “plan.pdf”";
    assert!(
        asks(&["Copy", there, "All files in it will be deleted."], "Skip this file"),
        "nothing asks here"
    );
}
