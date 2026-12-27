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
            "Submit \"Notes\" (com.example.notes) 1.1 build 57 for iOS to App Review? After approval it goes out, not before \
             10 January 2027, 09:00 UTC. In steps over several days; anyone can update by hand at once. On the store it is \
             also called \"Notizen\". Texts and pictures: appstoreconnect.apple.com/apps/1001."
        ]
    );
    let (fake, _) = sent_back(&desk, &json!({}));
    let asked = ask("submit", &desk, fake);
    assert!(
        asked.concat().contains(
            "App Review rejected it: this starts a new review and ends the conversation about the last one."
        ),
        "{asked:?}"
    );
    // More than fits into one: all of it is asked before anything is sent. What the person states stands there with
    // each question's name, in every part anew.
    let begins = "Fill in \"Notes\" (com.example.notes) 1.1 for iOS? ";
    let asked = ask("fill", &Desk::new(), apple());
    let parts: Vec<&str> = asked.iter().map(|q| q.strip_prefix(begins).unwrap()).collect();
    assert_eq!(
        parts,
        [
            "(1 of 8) Release it by itself on 10 January 2027, 09:00 UTC, or once Apple approves it if that is \
             later. In steps over several days; anyone can update by hand at once. Give build 57 to TestFlight group \
             \"Friends\": its testers get it at once.",
            "(2 of 8) Tell Apple that build 57 uses no encryption that needs export papers: a legal statement, \
             for good, and the first about this build. Give App Review the demo account. Tell App Review that the \
             app asks to sign in.",
            "(3 of 8) You state about age INFREQUENT for mature or suggestive themes. You state about age NONE \
             for alcohol tobacco or drug use or references, contests, gambling simulated, guns or other weapons, \
             horror or fear themes.",
            "(4 of 8) You state about age NONE for medical or treatment information, profanity or crude humor, \
             sexual content graphic and nudity, sexual content or nudity, violence cartoon or fantasy, violence \
             realistic.",
            "(5 of 8) You state about age NONE for violence realistic prolonged graphic or sadistic. You state \
             about age no for advertising, age assurance, dating and relationships, health or wellness topics, \
             loot box, messaging and chat, parental controls.",
            "(6 of 8) You state about age no for shared location, social media, social media age restricted, \
             unrestricted web access, user generated content. Replace 6 texts and settings: description (de-DE, \
             en-US), keywords (de-DE, en-US), name (de-DE).",
            "(7 of 8) Replace 6 texts and settings: primary category. A copy of what is replaced is saved on this \
             computer first. Create version 1.1 with the texts and pictures of the last one. Put build 57 into the \
             version.",
            "(8 of 8) Fill 7 empty settings of no language: copyright, review email, review first name, review last \
             name, review notes, review phone, secondary category. Fill 7 empty texts, in de-DE, en-US. Add 5 \
             pictures.",
        ]
    );
    assert_eq!(
        ask("store", &selling::other(), apple()),
        [
            "Change the store page of \"Notes\" (com.example.notes)? (1 of 2) It is on the App Store: this reaches \
             people at once, without a review. The price: 0.0 in USA becomes 4.99 in USA, and elsewhere what \
             matches. Newly offered in CHN. No longer offered in DEU.",
            "Change the store page of \"Notes\" (com.example.notes)? (2 of 2) You state that it uses content of \
             others, until now that it doesn't.",
        ]
    );
    let desk = uploading::built();
    let asked = ask("upload", &desk, Fake::new());
    assert!(
        asked.len() == 1
            && asked[0].starts_with(
                "Upload build 57 of version 1.1 of \"Notes\" (com.example.notes) for iOS? That uses up this build number."
            ),
        "{asked:?}"
    );
}
