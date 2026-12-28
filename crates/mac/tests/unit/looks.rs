use objc2_core_foundation::CGSize;

use super::*;

/// What lies on a page, the uppermost first, each with where it stands. `chrome` guesses the smallest one.
struct Page {
    things: Vec<(&'static str, CGRect)>,
    /// What the page said last, and what it is still asked, each with the look at which it answers.
    said: Option<usize>,
    asked: Vec<(CGPoint, usize)>,
    /// Until which look it is busy.
    busy: usize,
    now: usize,
}

fn at(x: f64, y: f64, width: f64, height: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(width, height))
}

fn holds(r: CGRect, p: CGPoint) -> bool {
    (r.origin.x..r.origin.x + r.size.width).contains(&p.x)
        && (r.origin.y..r.origin.y + r.size.height).contains(&p.y)
}

impl Page {
    fn new(things: Vec<(&'static str, CGRect)>, busy: usize) -> Page {
        Page { things, said: None, asked: Vec::new(), busy, now: 0 }
    }

    /// Chrome's answer: the page's last one where that thing is, and a guess elsewhere.
    fn lies(&mut self, p: CGPoint) -> &'static str {
        self.asked.push((p, self.busy.max(self.now + 1)));
        let known = self.said.map(|i| self.things[i]).filter(|t| holds(t.1, p));
        let size = |r: CGRect| r.size.width * r.size.height;
        let here = self.things.iter().filter(|t| holds(t.1, p));
        known.or(here.min_by(|a, b| size(a.1).total_cmp(&size(b.1))).copied()).map_or("", |t| t.0)
    }

    fn goes_on(&mut self) {
        self.now += 1;
        let now = self.now;
        for (p, _) in self.asked.extract_if(.., |(_, when)| *when <= now) {
            self.said = self.things.iter().position(|t| holds(t.1, p));
        }
    }

    /// After how many looks it is sure that the button lies there, if it is within these.
    fn sure(&mut self, looks: &mut Looks, within: usize) -> Option<usize> {
        let stands = self.things.iter().find(|t| t.0 == "button").unwrap().1;
        for n in 0..within {
            let there = self.lies(middle(stands)) == "button";
            match looks.sees(stands, there) {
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

fn free() -> Vec<(&'static str, CGRect)> {
    vec![BUTTON, ("body", at(0.0, 0.0, 800.0, 600.0))]
}

fn covered() -> Vec<(&'static str, CGRect)> {
    vec![("bar", at(0.0, 90.0, 800.0, 40.0)), BUTTON, ("body", at(0.0, 0.0, 800.0, 600.0))]
}

#[test]
fn a_control_counts_only_once_the_page_itself_has_named_it() {
    assert!(Page::new(free(), 0).sure(&mut Looks::new(0), 20).is_some());
    for busy in [0, 5, 60, 1000] {
        assert_eq!(
            Page::new(covered(), busy).sure(&mut Looks::new(0), 200),
            None,
            "covered, busy for {busy}"
        );
    }
}

#[test]
fn as_long_as_the_page_is_busy_nothing_is_known() {
    let mut looks = Looks::new(0);
    assert_eq!(Page::new(free(), 1000).sure(&mut looks, 200), None);
    assert!(!looks.covered(), "nobody has said that something lies over it");
    let after = Page::new(free(), 60).sure(&mut Looks::new(0), 200);
    assert!(after.is_some_and(|n| n > 60), "{after:?}");
}

/// The page said that it lies there, and then laid something over it. Chrome goes on naming it.
#[test]
fn what_the_page_said_before_doesnt_count() {
    for busy in [0, 60, 1000] {
        let mut page = Page::new(covered(), busy);
        page.said = Some(1);
        assert_eq!(page.sure(&mut Looks::new(0), 200), None, "busy for {busy}");
    }
}

#[test]
fn among_others_side_by_side_it_is_asked_further_away() {
    let mut things: Vec<_> = Vec::new();
    for (x, y) in (0..9).map(|n| (n % 3, n / 3)) {
        let name = if (x, y) == (1, 1) { "button" } else { "other" };
        things.push((name, at(100.0 + 80.0 * f64::from(x), 100.0 + 20.0 * f64::from(y), 80.0, 20.0)));
    }
    things.push(("body", at(0.0, 0.0, 800.0, 600.0)));
    let mut looks = Looks::new(0);
    let first = Page::new(things.clone(), 0).sure(&mut looks, 60).unwrap();
    // With the front it begins where that helped.
    let again = Page::new(things, 0).sure(&mut Looks::new(looks.place()), 60).unwrap();
    assert!(again < first && again < 8, "{first}, then {again}");
}

#[test]
fn what_was_said_of_another_place_doesnt_count_once_it_has_moved() {
    let (one, two) = (at(0.0, 0.0, 10.0, 10.0), at(0.0, 50.0, 10.0, 10.0));
    let mut looks = Looks::new(0);
    assert!(matches!(looks.sees(one, true), Next::Beside(_)));
    assert_eq!(looks.sees(one, false), Next::Again);
    assert!(matches!(looks.sees(one, true), Next::Beside(_)));
    assert_eq!(looks.sees(one, false), Next::Again);
    assert!(matches!(looks.sees(two, true), Next::Beside(_)), "it stands elsewhere now");
    assert_eq!(looks.sees(two, false), Next::Again);
    assert!(matches!(looks.sees(two, true), Next::Beside(_)));
    assert_eq!(looks.sees(two, false), Next::Again);
    assert_eq!(looks.sees(two, true), Next::Sure);
}
