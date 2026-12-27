//! What the person is asked, word for word.

use asc::api::Fake;
use serde_json::json;

use crate::bench::{Desk, apple};
use crate::client::{Client, yes};
use crate::resubmitting::sent_back;
use crate::submitting::ready;
use crate::{selling, uploading};

#[test]
fn what_the_person_is_asked() {
    let ask = |command: &str, desk: &Desk, fake: Fake| {
        Client::new(fake).run(desk, command, &mut yes).ends(0, "").asked
    };
    let desk = Desk::new();
    let (fake, _) = ready(&desk);
    assert_eq!(
        ask("submit", &desk, fake),
        [
            "Submit \"Notes\" (com.example.notes) 1.1 build 57 for IOS to App Review? On the store it is also called \
             \"Notizen\". After approval it goes out: SCHEDULED, not before 2027-01-10T09:00:00Z. It is phased: to more \
             people each day, for seven days. Texts and pictures: appstoreconnect.apple.com/apps/1001."
        ]
    );
    let (fake, _) = sent_back(&desk, &json!({}));
    let asked = ask("submit", &desk, fake);
    assert!(
        asked[0].contains(
            "App Review rejected it: this starts a new review and ends the conversation about the last one."
        ),
        "{asked:?}"
    );
    // The numbers are those of `compare`, which lists each change.
    let list = Desk::new().run("compare", &apple()).ends(1, "").said;
    let texts = list.lines().filter(|l| l.starts_with("differs ") || l.starts_with("then "));
    let texts =
        texts.filter(|l| !["upload", "encryption", "TestFlight", "version:"].iter().any(|w| l.contains(w)));
    let (new, old): (Vec<&str>, Vec<&str>) =
        texts.partition(|l| l.contains("Apple has nothing") || l.contains("another one, or none"));
    assert_eq!((old.len(), new.len()), (6, 45), "{old:#?}");
    // More than fits into one: all of it is asked before anything is sent.
    assert_eq!(
        ask("fill", &Desk::new(), apple()),
        [
            "Fill in \"Notes\" (com.example.notes) 1.1 for IOS? (1 of 2) Apple makes this version, with the texts of the \
             one before. Replace 6 texts and settings. What goes is kept on this computer first. Fill 45 empty places \
             and add 5 pictures. Give App Review the demo account.",
            "Fill in \"Notes\" (com.example.notes) 1.1 for IOS? (2 of 2) Tell Apple that build 57 uses no encryption \
             that needs export papers: a legal statement, for good. Give build 57 to TestFlight group \"Friends\": its \
             testers get it at once.",
        ]
    );
    assert_eq!(
        ask("store", &selling::other(), apple()),
        [
            "Change the store page of \"Notes\" (com.example.notes)? You state that it uses content of others. \
             The price goes from 0.0 in USA to 4.99 in USA, and elsewhere to what matches. Newly offered in CHN. No longer offered in DEU. It is on the App Store: this reaches people \
             at once, without a review."
        ]
    );
    let desk = uploading::built();
    let asked = ask("upload", &desk, Fake::new());
    assert!(
        asked.len() == 1
            && asked[0].starts_with(
                "Upload build 57 of version 1.1 of \"Notes\" (com.example.notes) for IOS? That uses up this build number."
            ),
        "{asked:?}"
    );
}
