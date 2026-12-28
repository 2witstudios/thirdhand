#[test]
fn whatever_went_down_goes_up_again() {
    let all = ["ctrl", "shift", "s", "s up", "shift up", "ctrl up"];
    for sent in 1..all.len() {
        let mut held = Vec::new();
        for key in all[..sent].iter().chain(&all[super::owed(all.len(), sent)..]) {
            match key.strip_suffix(" up") {
                Some(up) => assert_eq!(held.pop(), Some(up), "after {sent}"),
                None => held.push(*key),
            }
        }
        assert!(held.is_empty(), "after {sent}: {held:?}");
    }
}
