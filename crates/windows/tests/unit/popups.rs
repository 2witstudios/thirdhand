use super::*;

fn key(n: i32) -> Key {
    (vec![n], 0)
}

const BUILD: i32 = 1;
const TRACK: i32 = 2;

/// Pop-ups in a window with these lists: each its number, and its rows' numbers.
struct Window(Popups);

impl Window {
    fn opens(&mut self, popup: i32, there: &[(i32, &[i32])]) {
        self.0.done_to(Some(&key(popup)));
        let rows = keys(there);
        self.0.opens(&key(popup), rows.iter().map(|(k, l)| (k, Some(l))), 1_000);
    }

    /// The list a pop-up has in a look, if it says it is open.
    fn list(&mut self, popup: i32, open: bool, there: &[(i32, &[i32])], linked: Option<i32>) -> Option<i32> {
        let rows = keys(there);
        let rows: Vec<_> = rows.iter().map(|(k, l)| (k, Some(l))).collect();
        let o = self.0.0.iter_mut().find(|o| o.popup == key(popup))?;
        o.its(open, &rows, || linked.map(key)).map(|k| k.0[0])
    }
}

fn keys(there: &[(i32, &[i32])]) -> Vec<(Key, Key)> {
    there.iter().flat_map(|(list, rows)| rows.iter().map(|r| (key(*r), key(*list)))).collect()
}

fn window() -> Window {
    Window(Popups::default())
}

const BUILDS: (i32, &[i32]) = (10, &[11, 12]);
const TRACKS: (i32, &[i32]) = (20, &[21, 22]);
const FOUND: (i32, &[i32]) = (30, &[31, 32]);

#[test]
fn a_late_list_is_its() {
    let mut w = window();
    w.opens(BUILD, &[FOUND]);
    assert_eq!(w.list(BUILD, true, &[FOUND], None), None);
    // Asked for once more, as the engine does after a second.
    w.0.done_to(Some(&key(BUILD)));
    assert_eq!(w.list(BUILD, true, &[FOUND], None), None);
    assert!(!w.0.unsure(&key(BUILD)));
    assert_eq!(w.list(BUILD, true, &[FOUND, BUILDS], None), Some(10));
    // It keeps it, whatever is done and comes after that.
    w.0.done_to(None);
    assert_eq!(w.list(BUILD, true, &[FOUND, BUILDS, TRACKS], None), Some(10));
}

#[test]
fn a_list_that_is_there_again_is_its() {
    let mut w = window();
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[BUILDS], None), Some(10));
    assert_eq!(w.list(BUILD, false, &[BUILDS], None), None);
    // The last look still had the rows as it was opened again.
    w.opens(BUILD, &[BUILDS]);
    assert_eq!(w.list(BUILD, true, &[BUILDS], None), Some(10));
    // And one that the page makes anew each time.
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[(40, &[41])], None), Some(40));
}

#[test]
fn one_that_stays_open_gets_no_later_list() {
    let mut w = window();
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[BUILDS], None), Some(10));
    // Its list is gone, and it still says it is open.
    assert_eq!(w.list(BUILD, true, &[FOUND], None), Some(10));
    w.opens(TRACK, &[]);
    assert_eq!(w.list(TRACK, true, &[TRACKS], None), Some(20));
    assert_eq!(w.list(TRACK, false, &[TRACKS], None), None);
    // It was over once another was opened and its own list was gone.
    assert_eq!(w.list(BUILD, true, &[TRACKS], None), None);
    assert_eq!(w.list(BUILD, true, &[FOUND], None), None);
}

#[test]
fn a_list_that_two_share_goes_to_the_one_opened() {
    let mut w = window();
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[BUILDS], None), Some(10));
    // Build still says it is open, and Track fills the same list anew.
    w.opens(TRACK, &[]);
    let again = [(10, &[21, 22][..])];
    assert_eq!(w.list(BUILD, true, &again, None), None);
    assert_eq!(w.list(TRACK, true, &again, None), Some(10));
}

#[test]
fn of_two_that_load_neither_guesses() {
    let mut w = window();
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[], None), None);
    w.opens(TRACK, &[]);
    for there in [&[BUILDS][..], &[BUILDS, TRACKS], &[TRACKS]] {
        assert_eq!(w.list(TRACK, true, there, None), None);
        assert_eq!(w.list(BUILD, true, there, None), None);
    }
    assert!(w.0.unsure(&key(TRACK)));
    // Both are closed then, and the next try is sure.
    assert_eq!(w.0.give_up(), [key(BUILD), key(TRACK)]);
    assert_eq!(w.list(BUILD, false, &[], None), None);
    assert_eq!(w.list(TRACK, false, &[], None), None);
    w.opens(TRACK, &[]);
    assert_eq!(w.list(TRACK, true, &[TRACKS], None), Some(20));
}

#[test]
fn one_that_never_said_it_is_open_counts_too() {
    let mut w = window();
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, false, &[], None), None);
    w.opens(TRACK, &[]);
    assert_eq!(w.list(TRACK, true, &[BUILDS], None), None);
}

#[test]
fn what_the_page_links_is_known_among_others() {
    let mut w = window();
    w.opens(BUILD, &[]);
    w.opens(TRACK, &[]);
    assert_eq!(w.list(TRACK, true, &[BUILDS, TRACKS], Some(20)), Some(20));
    assert_eq!(w.list(BUILD, true, &[BUILDS, TRACKS], Some(10)), Some(10));
}

#[test]
fn what_the_person_does_in_that_app_can_have_brought_it() {
    for (used, list) in [(999, Some(10)), (1_000, None), (1_500, None)] {
        let mut w = window();
        w.opens(BUILD, &[]);
        w.0.person(|since| used >= since);
        assert_eq!(w.list(BUILD, true, &[BUILDS], None), list, "{used}");
        assert_eq!(w.0.unsure(&key(BUILD)), list.is_none(), "{used}");
    }
    // One whose list is known keeps it.
    let mut w = window();
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[BUILDS], None), Some(10));
    w.0.person(|_| true);
    assert_eq!(w.list(BUILD, true, &[BUILDS, FOUND], None), Some(10));
}

#[test]
fn what_the_person_opened_stays_open() {
    let mut w = window();
    // Opened here, and closed again without a list. Then the person opens it.
    w.opens(BUILD, &[]);
    assert_eq!(w.list(BUILD, true, &[], None), None);
    assert_eq!(w.list(BUILD, false, &[], None), None);
    assert_eq!(w.list(BUILD, true, &[], None), None);
    w.opens(TRACK, &[]);
    assert_eq!(w.list(TRACK, true, &[], None), None);
    // Track is closed. Build isn't, nor a third that was never opened here.
    assert_eq!(w.0.give_up(), [key(TRACK)]);
    assert!(!w.0.unsure(&key(BUILD)) && !w.0.unsure(&key(3)));
}

#[test]
fn a_list_that_something_else_brought_is_nobodys() {
    let mut w = window();
    w.opens(BUILD, &[]);
    // A button is pressed while it loads.
    w.0.done_to(Some(&key(99)));
    assert_eq!(w.list(BUILD, true, &[FOUND], None), None);
    // More rows in a list that was there before are no new list.
    let mut w = window();
    w.opens(BUILD, &[FOUND]);
    assert_eq!(w.list(BUILD, true, &[(30, &[33])], None), None);
}
