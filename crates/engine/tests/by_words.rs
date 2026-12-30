//! What a row or a button without a name is called.

use engine::by_words;
use hands::{Control, Place, Role};

fn says(role: Role, words: &str, place: &Place) -> Control {
    Control { role, label: words.into(), place: place.clone(), ..Control::default() }
}

fn page() -> Place {
    Place::page("https://shop.example.com/", None)
}

fn name(of: &Control, inside: &[Control]) -> Option<(String, bool)> {
    by_words(of, inside.iter())
}

#[test]
fn a_frames_words_are_no_name_for_what_is_around_it() {
    let shop = page();
    // Another website's, the same one's, and one that can't be told.
    for address in ["https://bank.example.org/", "https://shop.example.com/", ""] {
        let frame = Place::page(address, Some(&shop));
        for role in [Role::Row, Role::Button] {
            let of = says(role, "", &shop);
            let balance = says(Role::Text, "Balance", &frame);
            assert_eq!(name(&of, std::slice::from_ref(&balance)), None, "{address:?}");
            let all = [says(Role::Text, "Order 7", &shop), balance, says(Role::Text, "Open", &shop)];
            assert_eq!(name(&of, &all), Some(("Order 7 · Open".into(), true)), "{address:?}");
        }
    }
}

#[test]
fn a_name_has_eight_words_and_none_of_a_secret_or_a_dialog() {
    let shop = page();
    let of = says(Role::Row, "", &shop);
    let words: Vec<Control> = (1..=9).map(|n| says(Role::Text, &n.to_string(), &shop)).collect();
    assert_eq!(name(&of, &words[..8]), Some(("1 · 2 · 3 · 4 · 5 · 6 · 7 · 8".into(), true)));
    assert_eq!(name(&of, &words), Some(("1 · 2 · 3 · 4 · 5 · 6 · 7 · 8".into(), false)));
    let secret = Control { secure: true, ..says(Role::Field, "Password", &shop) };
    let all = [secret, words[0].clone(), says(Role::Dialog, "", &shop), words[1].clone()];
    assert_eq!(name(&of, &all), Some(("1".into(), true)));
    assert_eq!(name(&of, &[]), None);
}
