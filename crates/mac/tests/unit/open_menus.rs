use super::*;

#[test]
fn what_cant_be_known_is_neither_open_nor_shut() {
    let level = i64::from(CGWindowLevelForKey(CGWindowLevelKey::PopUpMenuWindowLevelKey));
    let menu = |id, pid| (Window { id, pid }, level);
    let (page, ours) = ((Window { id: 1, pid: 5 }, 0), Menus { pid: 5, before: vec![7] });
    let old = [page, menu(7, 5), menu(9, 6)];
    // macOS 26 keeps an old one that nobody can see, and may show that one again.
    assert_eq!(ours.among(&[page], &old), Open::No);
    assert_eq!(ours.among(&[page, menu(7, 5)], &old), Open::Yes);
    assert_eq!(ours.among(&[page], &[page, menu(8, 5)]), Open::Yes);
    for (here, all) in [(&[][..], &old[..]), (&old[..1], &[][..]), (&[][..], &[][..])] {
        assert_eq!(ours.among(here, all), Open::Untold);
    }
}
