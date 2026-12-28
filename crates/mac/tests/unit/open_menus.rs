use super::*;

#[test]
fn what_cant_be_known_is_neither_open_nor_shut() {
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    let menu = |id, pid| (Window { id, pid }, level);
    let (page, mut ours) = ((Window { id: 1, pid: 5 }, 0), Menus::new(5, None, vec![7]));
    let old = [page, menu(7, 5), menu(9, 6)];
    // macOS 26 keeps an old one that nobody can see, and may show that one again.
    assert_eq!(ours.among(&[page], &old), Open::No);
    assert_eq!(ours.among(&[page, menu(7, 5)], &old), Open::Yes);
    assert_eq!(ours.among(&[page], &[page, menu(8, 5)]), Open::Yes);
    for (here, all) in [(&[][..], &old[..]), (&old[..1], &[][..]), (&[][..], &[][..])] {
        assert_eq!(ours.among(here, all), Open::Untold);
    }
}

#[test]
fn one_that_left_the_screen_is_shut_while_its_button_is_there() {
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    let (button, list) = ((Window { id: 1, pid: 5 }, 0), (Window { id: 8, pid: 5 }, level));
    let theirs = (Window { id: 2, pid: 6 }, 0);
    let all = [theirs, button, list];
    let mut ours = Menus::new(5, Some(1), Vec::new());
    // Never seen on the screen: it can be open on another desktop.
    assert_eq!(ours.among(&[theirs, button], &all), Open::Yes);
    assert_eq!(ours.among(&all, &all), Open::Yes);
    // They went to another desktop, and came back.
    assert_eq!(ours.among(&[theirs], &all), Open::Yes);
    assert_eq!(ours.among(&all, &all), Open::Yes);
    assert_eq!(ours.among(&[theirs, button], &all), Open::No);
    // The button's window was closed.
    assert_eq!(ours.among(&[theirs], &[theirs, list]), Open::No);
    // One that was kept from before is used again, and they go to another desktop with it open.
    let mut again = Menus::new(5, Some(1), vec![8]);
    assert_eq!([&all[..], &all[..1]].map(|here| again.among(here, &all)), [Open::Yes; 2]);
    // Another list of the app isn't that one, and where the button is can be unknown.
    let another = (Window { id: 9, pid: 5 }, level);
    assert_eq!(ours.among(&[theirs, button], &[theirs, button, list, another]), Open::Yes);
    let mut unknown = Menus::new(5, None, Vec::new());
    assert_eq!([&all[..], &all[..2]].map(|here| unknown.among(here, &all)), [Open::Yes; 2]);
}
