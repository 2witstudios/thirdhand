//! The third look: what was tried against the three rules and didn't work.

use std::sync::{Arc, Mutex};

use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::json;

use crate::bench::{Desk, apple};
use crate::harness::{Client, describe, description, filled, once, quiet, set, yes};

/// Runs `fill` with something that happens right before the read with this number, counted from the yes. Gives the
/// client, and whether there were as many reads.
fn at(
    desk: &Desk,
    fake: Fake,
    n: usize,
    then: impl Fn(&Fake) + Send + Sync + 'static,
) -> (Client, bool, String) {
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let seen = Arc::new(Mutex::new(0));
    let (count, then) = (Arc::clone(&seen), Arc::new(then));
    let (mut open, mut once) = (false, once());
    let told = client.run(desk, "fill", &mut |q| {
        if !open {
            open = true;
            let (count, then) = (Arc::clone(&count), Arc::clone(&then));
            apple.before(move |r, fake| {
                if r.method == "GET" {
                    let mut count = count.lock().unwrap();
                    if *count == n {
                        then(fake);
                    }
                    *count += 1;
                }
            });
        }
        once(q)
    });
    let reached = *seen.lock().unwrap() > n;
    (client, reached, told.said)
}

/// A text typed before any read after the yes, the last one before the write included, is never written over.
#[test]
fn a_text_typed_before_any_read_stays() {
    let desk = quiet();
    let before = filled(&desk);
    describe(&before, "Someone's own.");
    let mut n = 0;
    loop {
        let fake = apple();
        fake.store.replace(before.store.borrow().clone());
        let (client, reached, said) = at(&desk, fake, n, |fake| describe(fake, "Typed meanwhile."));
        if !reached {
            break;
        }
        assert_eq!(description(&client.apple.fake()), "Typed meanwhile.", "{n}: {said}");
        n += 1;
    }
    assert!(n > 20, "{n}");
}

/// A public link that is opened before any read: the build doesn't go to a group that was told as closed.
#[test]
fn a_group_opened_before_any_read_doesnt_get_the_build() {
    let desk = Desk::new();
    let before = filled(&desk);
    {
        let mut store = before.store.borrow_mut();
        // The group doesn't have the build yet.
        store.things.iter_mut().filter(|t| t.kind == "betaGroups").for_each(|t| {
            t.links.remove("builds");
        });
    }
    let writes = |c: &Client| c.apple.writes().iter().filter(|w| w.contains("/v1/betaGroups/")).count();
    let (mut n, mut stopped) = (0, 0);
    loop {
        let fake = apple();
        fake.store.replace(before.store.borrow().clone());
        let (client, reached, said) =
            at(&desk, fake, n, |fake| set(fake, "betaGroups", "publicLinkEnabled", &json!(true)));
        if !reached {
            break;
        }
        // Opened only after the build had gone there: that is the person's own doing.
        let late = said.contains("wrote   TestFlight group");
        assert!(late || writes(&client) == 0, "{n}: {said}");
        stopped += usize::from(!late);
        n += 1;
    }
    assert!(stopped > 20, "{stopped} of {n}");
}

/// The order of the pictures is changed before any read. It stays.
#[test]
fn an_order_made_before_any_read_stays() {
    let desk = quiet();
    let before = filled(&desk);
    describe(&before, "Someone's own.");
    let order = |fake: &Fake| -> Vec<String> {
        let store = fake.store.borrow();
        let ours =
            store.all("appAssetLibraryPlacements").filter(|p| p.app == OURS && !p.linked("image").is_empty());
        ours.map(|p| p.id.clone()).collect()
    };
    let turn = |fake: &Fake| fake.store.borrow_mut().things.reverse();
    let mut n = 0;
    loop {
        let fake = apple();
        fake.store.replace(before.store.borrow().clone());
        let mut theirs = order(&fake);
        theirs.reverse();
        let (client, reached, said) = at(&desk, fake, n, turn);
        if !reached {
            break;
        }
        let writes = client.apple.writes();
        assert!(!writes.iter().any(|w| w.contains("Placement")), "{n}: {writes:?}\n{said}");
        assert_eq!(order(&client.apple.fake()), theirs, "{n}: {said}");
        n += 1;
    }
    assert!(n > 20, "{n}");
}

/// Values that aren't what they should be, in every place of a brief that stands in a question.
#[test]
fn versions_numbers_and_countries_hold_no_words() {
    for (from, to) in [
        ("version = \"1.1\"", "version = \"1.1 for nobody\""),
        ("version = \"1.1\"", "version = \"1.\u{661}\""),
        ("build = \"57\"", "build = \"57 of a test\""),
        ("platform = \"IOS\"", "platform = \"IOS as a test\""),
        ("release = \"SCHEDULED\"", "release = \"NEVER\""),
        ("gambling = false", "gambling = \"NOT-SENT\""),
        ("contests = \"NONE\"", "contests = \"NOT-SENT\""),
        ("base = \"USA\"", "base = \"NOT\""),
    ] {
        let desk = quiet().with(from, to);
        for command in ["fill", "store", "submit"] {
            let told = Client::new(apple()).run(&desk, command, &mut yes);
            assert_eq!(told.asked, Vec::<String>::new(), "{command} {to}");
        }
    }
}
