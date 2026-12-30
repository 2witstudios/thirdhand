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

#[test]
fn a_window_that_the_key_opened_did_not_get_it() {
    let (ours, dialog, opened) = ((1, 7), (2, 7), (3, 7));
    let strayed = |now| super::strayed(now, ours, &[ours.0, dialog.0]);
    assert_eq!([ours, dialog, opened].map(strayed), [false, true, false]);
}

#[test]
fn another_app_may_have_got_it_also_if_it_is_new_or_nobody_is_there() {
    let strayed = |now| super::strayed(now, (1, 7), &[1]);
    assert_eq!([(4, 8), (0, 0)].map(strayed), [true, true]);
}
