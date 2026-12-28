use std::collections::VecDeque;

use objc2_core_foundation::CGSize;

use super::*;

/// What lies on a page, the uppermost first, each with where it stands. `body` holds all of it, and is what is around the button.
struct Model {
    things: Vec<(&'static str, CGRect)>,
    /// What the page said last, and what it was asked and hasn't answered.
    said: Option<usize>,
    asked: VecDeque<CGPoint>,
    /// In milliseconds: now, until when it is asked about this, until when the page is busy, and how long it then takes for each answer.
    now: u64,
    end: u64,
    busy: u64,
    each: u64,
}

fn at(x: f64, y: f64, width: f64, height: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(width, height))
}

fn holds(r: CGRect, p: CGPoint) -> bool {
    (r.origin.x..r.origin.x + r.size.width).contains(&p.x)
        && (r.origin.y..r.origin.y + r.size.height).contains(&p.y)
}

impl Model {
    fn new(things: Vec<(&'static str, CGRect)>, busy: u64, each: u64) -> Model {
        Model { things, said: None, asked: VecDeque::new(), now: 0, end: 500, busy, each }
    }

    /// As from the front: the place beside it is asked, the app comes, and there is little time.
    fn in_front(&mut self, place: usize) -> Result<(CGPoint, usize), Unsure> {
        self.names(beside(BUTTON.1, place));
        self.end = self.now + 30;
        self.wait(Duration::from_millis(30));
        self.end = self.now + 80;
        says(self, Some(place))
    }
}

impl Page for Model {
    fn stands(&mut self) -> Option<CGRect> {
        Some(BUTTON.1)
    }

    /// The page's last answer if that thing reaches here, and else the smallest that stands here.
    fn names(&mut self, p: CGPoint) -> Named {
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

    fn wait(&mut self, long: Duration) -> bool {
        for _ in 0..long.as_millis() {
            self.now += 1;
            if self.now >= self.busy
                && self.now.is_multiple_of(self.each)
                && let Some(p) = self.asked.pop_front()
            {
                self.said = self.things.iter().position(|t| holds(t.1, p));
            }
        }
        self.now < self.end
    }
}

const BUTTON: (&str, CGRect) =
    ("button", CGRect { origin: CGPoint { x: 100.0, y: 100.0 }, size: CGSize { width: 80.0, height: 20.0 } });
const BODY: (&str, CGRect) =
    ("body", CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 800.0, height: 600.0 } });

/// Alone, and with eight others edge to edge around it.
fn pages() -> [Vec<(&'static str, CGRect)>; 2] {
    let place = |n| at(100.0 + 80.0 * f64::from(n % 3 - 1), 100.0 + 20.0 * f64::from(n / 3 - 1), 80.0, 20.0);
    let all = (0..9).map(|n| (if n == 4 { "button" } else { "other" }, place(n)));
    [vec![BUTTON, BODY], all.chain([BODY]).collect()]
}

/// Larger than the button, so that the guess is the button: over all around it, and over it alone.
fn covers() -> [(&'static str, CGRect); 2] {
    [("cover", at(0.0, 90.0, 800.0, 40.0)), ("cover", at(98.0, 99.0, 84.0, 22.0))]
}

fn covered() -> impl Iterator<Item = Vec<(&'static str, CGRect)>> {
    pages().into_iter().flat_map(|page| covers().map(|cover| [&[cover], &page[..]].concat()))
}

#[test]
fn what_lies_free_is_sure_while_little_time_passes() {
    for (page, long) in pages().into_iter().zip([60, 120]) {
        for each in 1..=4 {
            let mut page = Model::new(page.clone(), 0, each);
            let (_, place) = says(&mut page, None).unwrap();
            assert!(page.now <= long, "after {} ms, {each} for an answer", page.now);
            let from = page.now;
            assert_eq!(page.in_front(place), Ok((middle(BUTTON.1), place)));
            assert!(page.now - from <= 30 + 12 * each, "{} ms in front", page.now - from - 30);
        }
    }
}

#[test]
fn what_is_covered_is_never_sure() {
    for page in covered() {
        for (busy, each) in
            [0, 5, 30, 70, 200, 499, 5000].into_iter().flat_map(|b| (1..=12).map(move |e| (b, e)))
        {
            let mut model = Model::new(page.clone(), busy, each);
            let said = says(&mut model, None);
            assert!(said.is_err(), "busy for {busy} ms, {each} for an answer: {said:?}");
        }
    }
}

/// It lay free, and is covered as the app comes. Whatever was asked before and isn't answered yet comes in between.
#[test]
fn what_is_covered_later_isnt_sure_in_front() {
    for (page, cover) in pages().into_iter().flat_map(|p| covers().map(|c| (p.clone(), c))) {
        for (busy, each) in [0, 5, 30, 40, 70, 200].into_iter().flat_map(|b| (1..=12).map(move |e| (b, e))) {
            let mut model = Model::new(page.clone(), 0, each);
            let Ok((_, place)) = says(&mut model, None) else { continue };
            model.things.insert(0, cover);
            model.said = model.said.map(|i| i + 1);
            model.busy = model.now + busy;
            let said = model.in_front(place);
            assert!(said.is_err(), "busy for {busy} ms, {each} for an answer: {said:?}");
        }
    }
}

/// Says what it was given for the middle, one after another, and stands there.
struct Script(Vec<(CGRect, Named)>);

impl Page for Script {
    fn stands(&mut self) -> Option<CGRect> {
        self.0.last().map(|said| said.0)
    }

    fn names(&mut self, at: CGPoint) -> Named {
        if self.0.last().is_none_or(|said| middle(said.0) != at) {
            return Named::Around;
        }
        self.0.pop().unwrap().1
    }

    fn wait(&mut self, _: Duration) -> bool {
        !self.0.is_empty()
    }
}

/// A cover named after it, or that it stands elsewhere by now, makes the control's name a guess again.
#[test]
fn what_was_named_around_it_counts_only_for_the_next_look() {
    use Named::{Around, Control, Other};
    let (here, there) = (BUTTON.1, at(100.0, 300.0, 80.0, 20.0));
    let says = |all: &[(CGRect, Named)]| {
        says(&mut Script(all.iter().rev().copied().collect()), Some(0)).map(|said| said.0)
    };
    assert_eq!(says(&[(here, Control), (here, Around), (here, Control)]), Ok(middle(here)));
    assert!(says(&[(here, Around), (here, Other), (here, Control)]).is_err());
    assert!(says(&[(here, Around), (there, Control)]).is_err());
    assert_eq!(says(&[(here, Around), (there, Around), (there, Control)]), Ok(middle(there)));
}

#[test]
fn a_silent_page_is_told_from_a_cover() {
    for page in pages() {
        assert_eq!(says(&mut Model::new(page, 5000, 1), None), Err(Unsure::Silent));
    }
    for page in covered() {
        assert_eq!(says(&mut Model::new(page, 0, 1), None), Err(Unsure::Covered));
    }
}
