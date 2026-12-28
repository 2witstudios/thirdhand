use std::collections::VecDeque;

use objc2_core_foundation::CGSize;

use super::*;

/// What lies on a page, the uppermost first, each with where it stands. `body` holds all of it, and is what is around the button.
struct Page {
    things: Vec<(&'static str, CGRect)>,
    /// What the page said last, and what it was asked and hasn't answered.
    said: Option<usize>,
    asked: VecDeque<CGPoint>,
    /// Until which look it is busy, and how many answers it gives between two looks from then on.
    busy: usize,
    answers: usize,
    now: usize,
}

fn at(x: f64, y: f64, width: f64, height: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(width, height))
}

fn holds(r: CGRect, p: CGPoint) -> bool {
    (r.origin.x..r.origin.x + r.size.width).contains(&p.x)
        && (r.origin.y..r.origin.y + r.size.height).contains(&p.y)
}

const ALL: usize = usize::MAX;

impl Page {
    fn new(things: Vec<(&'static str, CGRect)>, busy: usize, answers: usize) -> Page {
        Page { things, said: None, asked: VecDeque::new(), busy, answers, now: 0 }
    }

    /// Chrome's answer: the page's last one if that thing reaches here, and else the smallest that stands here.
    fn lies(&mut self, p: CGPoint) -> Named {
        self.asked.push_back(p);
        let known = self.said.map(|i| self.things[i]).filter(|t| holds(t.1, p));
        let size = |r: CGRect| r.size.width * r.size.height;
        let here = self.things.iter().filter(|t| holds(t.1, p));
        match known.or(here.min_by(|a, b| size(a.1).total_cmp(&size(b.1))).copied()).map(|t| t.0) {
            Some("button") => Named::Control,
            Some("body") => Named::Around,
            _ => Named::Other,
        }
    }

    fn goes_on(&mut self) {
        self.now += 1;
        if self.now < self.busy {
            return;
        }
        for p in self.asked.drain(..self.answers.min(self.asked.len())) {
            self.said = self.things.iter().position(|t| holds(t.1, p));
        }
    }

    /// After how many looks it is sure that the button lies there, if it is within these.
    fn sure(&mut self, looks: &mut Looks, within: usize) -> Option<usize> {
        let stands = self.things.iter().find(|t| t.0 == "button").unwrap().1;
        for n in 0..within {
            let named = self.lies(middle(stands));
            match looks.sees(stands, named) {
                Next::Sure => return Some(n),
                Next::Beside(p) => drop(self.lies(p)),
                Next::Again => {}
            }
            self.goes_on();
        }
        None
    }
}

const BUTTON: (&str, CGRect) =
    ("button", CGRect { origin: CGPoint { x: 100.0, y: 100.0 }, size: CGSize { width: 80.0, height: 20.0 } });
const BODY: (&str, CGRect) =
    ("body", CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 800.0, height: 600.0 } });

fn free() -> Vec<(&'static str, CGRect)> {
    vec![BUTTON, BODY]
}

fn covered() -> Vec<(&'static str, CGRect)> {
    vec![("bar", at(0.0, 90.0, 800.0, 40.0)), BUTTON, BODY]
}

/// Others right beside the button on some sides, and between them the body.
fn beside_others(cover: bool) -> Vec<(&'static str, CGRect)> {
    let mut things = Vec::new();
    if cover {
        // Larger than the button, so that the guess is the button, and over no place beside it.
        things.push(("cover", at(98.0, 103.0, 84.0, 21.0)));
    }
    things.push(BUTTON);
    things.extend([("other", at(180.0, 100.0, 80.0, 20.0)), ("other", at(100.0, 76.0, 80.0, 24.0))]);
    things.push(BODY);
    things
}

#[test]
fn a_control_counts_only_once_the_page_itself_has_named_it() {
    for answers in [1, 3, ALL] {
        assert!(Page::new(free(), 0, answers).sure(&mut Looks::new(0), 60).is_some(), "{answers}");
        for busy in [0, 5, 60, 1000] {
            let covered = Page::new(covered(), busy, answers).sure(&mut Looks::new(0), 400);
            assert_eq!(covered, None, "covered, busy for {busy}, {answers} answers at a time");
        }
    }
}

#[test]
fn as_long_as_the_page_is_busy_nothing_is_known() {
    let mut looks = Looks::new(0);
    assert_eq!(Page::new(free(), 1000, ALL).sure(&mut looks, 200), None);
    assert!(!looks.covered(), "nobody has said that something lies over it");
    let after = Page::new(free(), 60, ALL).sure(&mut Looks::new(0), 400);
    assert!(after.is_some_and(|n| n > 60), "{after:?}");
}

/// The page said that it lies there, and then laid something over it. Chrome goes on naming it.
#[test]
fn what_the_page_said_before_doesnt_count() {
    for busy in [0, 60, 1000] {
        let mut page = Page::new(covered(), busy, ALL);
        page.said = Some(1);
        assert_eq!(page.sure(&mut Looks::new(0), 200), None, "busy for {busy}");
    }
}

/// A cover over the middle alone. An answer about a neighbour makes Chrome guess again, and that names the button.
#[test]
fn an_answer_about_a_neighbour_is_no_word_for_the_control() {
    for answers in 1..=8 {
        for busy in [0, 5, 20, 60, 100] {
            let sure = Page::new(beside_others(true), busy, answers).sure(&mut Looks::new(0), 600);
            assert_eq!(sure, None, "busy for {busy}, {answers} answers at a time");
        }
        let free = Page::new(beside_others(false), 0, answers).sure(&mut Looks::new(0), 125);
        assert!(free.is_some(), "{answers} answers at a time");
    }
}

/// Questions of an earlier look, about places beside it, are answered while this one looks.
#[test]
fn what_an_earlier_look_asked_doesnt_count() {
    for waiting in [5, 20, 60] {
        for answers in 1..=3 {
            let mut page = Page::new(beside_others(true), 0, answers);
            let stands = BUTTON.1;
            // The body, then a neighbour: each pair looks like a turn if the cover is missed in between.
            for n in 0..waiting {
                let place = if n % 2 == 0 { CGPoint::new(20.0, 300.0) } else { CGPoint::new(220.0, 110.0) };
                page.asked.extend([place, middle(stands)]);
            }
            let sure = page.sure(&mut Looks::new(waiting), 600);
            assert_eq!(sure, None, "{waiting} waiting, {answers} answers at a time");
        }
    }
}

/// A page that is silent holds all it was asked, however long ago that was, and may answer it all at once.
#[test]
fn what_was_asked_stays_open_for_as_long_as_the_page_is_silent() {
    let after = |secs| Moment::default() + std::time::Duration::from_secs(secs);
    let (mut open, mut page, mut asked) = (Open::default(), Page::new(beside_others(true), ALL, 1), 0);
    for secs in [0, 6] {
        let mut looks = Looks::new(open.count(after(secs)));
        assert_eq!(page.sure(&mut looks, 60), None);
        open.after(&looks, after(secs));
        asked += looks.asked + looks.open - looks.before + 1;
    }
    // The body and a neighbour in turn, and nobody sees that the cover was named in between.
    page.asked = (0..20)
        .map(|n| if n % 2 == 0 { CGPoint::new(20.0, 300.0) } else { CGPoint::new(220.0, 110.0) })
        .collect();
    page.busy = 0;
    let mut looks = Looks::new(open.count(after(12)));
    assert_eq!(looks.open, asked, "all of both looks are still open");
    assert_eq!(page.sure(&mut looks, 600), None);
    // It has answered, so from now on the time counts.
    assert!(looks.heard);
    open.after(&looks, after(12));
    assert!(open.count(after(21)) > 0);
    let left = open.count(after(22));
    assert_eq!(left, 0);
    assert!(Page::new(free(), 0, 1).sure(&mut Looks::new(left), 125).is_some());
}

/// Eight more right beside the button, on all sides.
fn in_the_middle() -> Vec<(&'static str, CGRect)> {
    let place = |n| at(100.0 + 80.0 * f64::from(n % 3 - 1), 100.0 + 20.0 * f64::from(n / 3 - 1), 80.0, 20.0);
    (0..9).map(|n| (if n == 4 { "button" } else { "other" }, place(n))).chain([BODY]).collect()
}

/// Then an answer about a neighbour makes the button the guess again each time.
#[test]
fn a_cover_is_nothing_around_the_control() {
    let mut things = in_the_middle();
    things.insert(0, ("cover", at(98.0, 99.0, 84.0, 22.0)));
    for answers in 1..=4 {
        for busy in [0, 5, 20, 60] {
            let sure = Page::new(things.clone(), busy, answers).sure(&mut Looks::new(0), 600);
            assert_eq!(sure, None, "busy for {busy}, {answers} answers at a time");
        }
    }
}

/// What was named before a cover was seen says nothing of what comes after it.
#[test]
fn turns_begin_anew_once_a_cover_was_named() {
    use Named::{Around, Control, Other};
    let mut looks = Looks::new(0);
    let all = [Control, Around, Control, Other, Control, Around, Control];
    assert!(all.iter().all(|named| looks.sees(BUTTON.1, *named) != Next::Sure));
    assert_eq!(looks.sees(BUTTON.1, Around), Next::Again);
    assert_eq!(looks.sees(BUTTON.1, Control), Next::Sure);
}

#[test]
fn once_a_place_has_helped_no_other_is_asked() {
    let mut looks = Looks::new(5);
    let Next::Beside(helps) = looks.sees(BUTTON.1, Named::Control) else { panic!("asked nothing") };
    looks.sees(BUTTON.1, Named::Around);
    assert_eq!(looks.sees(BUTTON.1, Named::Control), Next::Beside(helps));
    assert!((0..50).all(|_| looks.sees(BUTTON.1, Named::Control) == Next::Again));
}

#[test]
fn among_others_side_by_side_it_is_asked_further_away() {
    let things = in_the_middle();
    let mut looks = Looks::new(0);
    let sure = Page::new(things, 0, ALL).sure(&mut looks, 125);
    assert!(sure.is_some() && looks.place >= SIDES, "{sure:?} by place {}", looks.place);
}

#[test]
fn what_was_said_of_another_place_doesnt_count_once_it_has_moved() {
    let (one, two) = (at(0.0, 0.0, 10.0, 10.0), at(0.0, 50.0, 10.0, 10.0));
    let mut looks = Looks::new(0);
    let turn = |looks: &mut Looks, stands| {
        assert_eq!(looks.sees(stands, Named::Around), Next::Again);
        looks.sees(stands, Named::Control)
    };
    assert!(matches!(looks.sees(one, Named::Control), Next::Beside(_)));
    assert!(matches!(turn(&mut looks, one), Next::Beside(_)));
    assert!(matches!(looks.sees(two, Named::Control), Next::Beside(_)), "it stands elsewhere now");
    // Two were asked at the old place, so it takes two turns more.
    for _ in 0..3 {
        assert!(matches!(turn(&mut looks, two), Next::Beside(_)));
    }
    assert_eq!(turn(&mut looks, two), Next::Sure);
}
