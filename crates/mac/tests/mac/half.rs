//! The person has half an address typed and is in their own app. The agent clicks a field of the page from behind, the browser gets the
//! front, one key, and the front goes back at once. In what does the key land? First each place has to show that it counts.
use super::*;

const IDLE: usize = 36;
const HANGS: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Landed {
    page: usize,
    bar: usize,
    theirs: usize,
}

impl Landed {
    fn since(self, was: Landed) -> Landed {
        Landed {
            page: self.page.saturating_sub(was.page),
            bar: self.bar.saturating_sub(was.bar),
            theirs: self.theirs.saturating_sub(was.theirs),
        }
    }

    fn and(self, more: Landed) -> Landed {
        Landed { page: self.page + more.page, bar: self.bar + more.bar, theirs: self.theirs + more.theirs }
    }
}

impl Browser {
    /// Their letters stand in the address bar, new each time, and their app is in front.
    fn half(&self) -> CFRetained<AXUIElement> {
        assert!(Command::new("open").args(["-a", self.name]).status().unwrap().success());
        form::wait("the browser in front", || (form::front() == Some(self.pid)).then_some(()));
        pause(300);
        key(None, 37, CGEventFlags::MaskCommand);
        pause(300);
        (0..2).for_each(|_| key(None, 12, CGEventFlags::empty()));
        let bar = form::wait("half an address", || {
            has_cursor(self.pid).filter(|b| text(b).starts_with("qq") && !text(b).contains('a'))
        });
        bring(self.theirs);
        // Longer than what still counts as theirs while a step begins.
        pause(2500);
        bar
    }

    /// Where the letter is that `does` sends: each of the three places is read before and after.
    fn landed(&self, bar: &AXUIElement, theirs: &form::Form, does: impl FnOnce()) -> Landed {
        let was = self.places(bar, theirs);
        does();
        pause(700);
        self.places(bar, theirs).since(was)
    }

    fn places(&self, bar: &AXUIElement, theirs: &form::Form) -> Landed {
        Landed {
            page: told().iter().filter(|t| t.contains(" key a in")).count(),
            bar: text(bar).matches('a').count(),
            theirs: theirs.told_by(1).iter().filter(|t| *t == "KEY 0").count(),
        }
    }

    /// A letter sent to each place on purpose is counted there, and nowhere else.
    fn counts(&self, theirs: &form::Form) {
        let send = || key(Some(self.pid), 0, CGEventFlags::empty());
        for n in 1..=3 {
            let bar = self.half();
            let own = self.landed(&bar, theirs, || key(None, 0, CGEventFlags::empty()));
            let typed = self.landed(&bar, theirs, || {
                bring(self.pid);
                send();
                pause(300);
                bring(self.theirs);
            });
            let bar = self.half();
            let page = self.landed(&bar, theirs, || {
                bring(self.pid);
                click(placed::placed(self.pid, "Bar", 40.0));
                pause(300);
                send();
                pause(300);
                bring(self.theirs);
            });
            println!(
                "BAR {}, HALF counter {n}: for their app {own:?}, for the bar {typed:?}, for the page {page:?}",
                self.name
            );
            assert_eq!(own, Landed { theirs: 1, ..Landed::default() }, "their app isn't counted");
            assert_eq!(typed, Landed { bar: 1, ..Landed::default() }, "the address bar isn't counted");
            assert_eq!(page, Landed { page: 1, ..Landed::default() }, "the page isn't counted");
        }
    }

    /// After our letter landed in the page they go back to the browser themselves, as from the Dock, and type on. They left the cursor in
    /// the bar. A click of theirs would say by itself where the letter goes.
    pub(crate) fn they_type_on(&self, theirs: &form::Form, clicks: bool) {
        for n in 1..=5 {
            let bar = self.half();
            // Without a step of ours nothing of ours is sent either: that is how it goes without an agent.
            let (said, ours) = if clicks {
                let said = self.act(json!({"do": "click", "target": self.number_of("Mine")}));
                pause(3200);
                (said, self.landed(&bar, theirs, || key(Some(self.pid), 0, CGEventFlags::empty())))
            } else {
                pause(3200);
                ("none".into(), Landed::default())
            };
            let (before, mut after) = (sort(self.pid), String::new());
            let next = self.landed(&bar, theirs, || {
                assert!(Command::new("open").args(["-a", self.name]).status().unwrap().success());
                form::wait("the browser in front", || (form::front() == Some(self.pid)).then_some(()));
                pause(500);
                after = sort(self.pid);
                key(None, 0, CGEventFlags::empty());
            });
            println!(
                "BAR {}, HALF they go back, our click {clicks}, {n}: our letter {ours:?}, their next one {next:?}, the bar {:?}, cursor in {before}, back in front in {after}, after their letter in {}, the click {said}",
                self.name,
                text(&bar),
                sort(self.pid)
            );
        }
    }

    pub(crate) fn half_typed(&self, theirs: &form::Form) {
        self.counts(theirs);
        self.they_type_on(theirs, false);
        self.they_type_on(theirs, true);
        for (hangs, rounds) in [(false, IDLE), (true, HANGS)] {
            let (mut lent, mut all, mut late) = (0, Landed::default(), Landed::default());
            let (mut nowhere, mut kept) = (0, 0);
            for n in 1..=rounds {
                let bar = self.half();
                let said = self.act(json!({"do": "click", "target": self.number_of("Mine")}));
                // What comes forward sooner after a step of ours counts as our doing, and the hands send it back.
                pause(3200);
                let named = sort(self.pid);
                let one = self.landed(&bar, theirs, || {
                    bring(self.pid);
                    if hangs {
                        signal("-STOP", self.pid);
                    }
                    key(Some(self.pid), 0, CGEventFlags::empty());
                    lent += usize::from(form::front() == Some(self.pid));
                    assert!(mac_hands::quirks::bring_without_windows(self.theirs.into()));
                    if hangs {
                        pause(400);
                        signal("-CONT", self.pid);
                    }
                    form::wait("theirs back", || (form::front() == Some(self.theirs)).then_some(()));
                });
                let was = self.places(&bar, theirs);
                pause(1000);
                let more = self.places(&bar, theirs).since(was);
                (all, late) = (all.and(one), late.and(more));
                nowhere += usize::from(one.and(more) == Landed::default());
                let holds = text(&bar).starts_with("qq");
                kept += usize::from(holds);
                if (one != Landed { page: 1, ..Landed::default() }) || !holds || n == 1 {
                    println!(
                        "       round {n}: {one:?}, late {more:?}, cursor in {named}, the bar {:?}, the click {said}",
                        text(&bar)
                    );
                }
            }
            println!(
                "BAR {}, HALF typed address, {}, front lent in {lent} of {rounds}: the letter landed {all:?}, only after 0.7 s {late:?}, nowhere {nowhere}, their half address still there {kept} times",
                self.name,
                if hangs { "hangs for 0.4 s" } else { "idle" },
            );
            assert_eq!(lent, rounds, "the front wasn't lent each time");
        }
    }
}
