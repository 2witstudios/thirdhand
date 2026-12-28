//! An app that has the front by our doing is asked back until it is back, and only that long. macOS can't be made to pass
//! over a request, so the form is lent the front and only what would ask again is started.

use front::back::see_it_back;

use super::*;

/// Longer than it goes on asking.
fn stays_long(pid: u32) {
    (0..11).for_each(|_| stays(pid));
}

/// Nobody does anything.
pub(super) fn alone(form: &Form) {
    assert!(lend(form));
    let from = clock::now();
    see_it_back(form.theirs.into(), front::now());
    form::wait("their app to be back", || shows(form.theirs).then_some(()));
    let took = clock::now().since(from);
    println!("       back after {took:?}");
    assert!((90..350).contains(&took.as_millis()), "one request, 0.1 s after the first");
    stays(form.theirs);
}

/// They click on the form's title, once they can have seen it.
pub(super) fn they_click(form: &Form) {
    assert!(lend(form));
    stays(form.run);
    let high = CGDisplayBounds(CGMainDisplayID()).size.height;
    see_it_back(form.theirs.into(), front::now());
    click(CGPoint::new(300.0, high - 552.0));
    stays_long(form.run);
}

/// They go to another app. A request now would take them out of it.
pub(super) fn they_switch(form: &Form) {
    let finder = Mac::default().find("com.apple.finder").expect("Finder").run;
    assert!(lend(form));
    see_it_back(form.theirs.into(), front::now());
    assert!(quirks::bring_without_windows(finder));
    let finder = u32::try_from(finder).unwrap();
    form::wait("Finder in front", || shows(finder).then_some(()));
    stays_long(finder);
}

/// The agent does something in the form from behind, another app is lent the front, and theirs is asked for. They click the form before
/// theirs is there. It comes after theirs, and once was sent back as an app that came by our doing.
pub(super) fn they_click_a_third(form: &Form) {
    use engine::guard::{Case, Guard, Verdict};
    use engine::rules::{Caller, Level};
    let mac = Mac::default();
    let (lent, _gone) = ends::another(&["aside"]);
    let app = mac.find(&form.run.to_string()).unwrap();
    let view = mac.read(&app, Scope::Whole, soon()).unwrap();
    let go = view.controls.iter().find(|c| c.role == Role::Button && c.label == "Go").unwrap();
    let at =
        form::wait("a place where the form can be seen", || seen::seen_of(form.run, &[lent, form.theirs]));
    ends::mouse(CGEventType::MouseMoved, at);
    let table = engine::table::Table::new(Caller::at(Level::Full), Vec::new());
    let (mut before, mut wrong) = (0, 0);
    for _ in 0..ends::times(5) {
        if !shows(form.theirs) {
            assert!(quirks::bring_without_windows(form.theirs.into()));
            form::wait("their app in front", || shows(form.theirs).then_some(()));
        }
        // Whatever was clicked or done in the last round is over.
        std::thread::park_timeout(Duration::from_millis(1100));
        let case = Case {
            app: app.clone(),
            action: hands::Action::Press(go.clone()),
            view: &view,
            marked: false,
            stood: false,
            gone: &[],
            now: clock::now(),
        };
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
        mac.act(permit, soon()).unwrap();
        front::prepare(lent.into());
        assert!(front::lend(lent.into(), TICKET, soon()));
        front::give_back();
        let down = clock::now();
        ends::mouse(CGEventType::LeftMouseDown, at);
        std::thread::park_timeout(Duration::from_millis(5));
        ends::mouse(CGEventType::LeftMouseUp, at);
        let mut theirs = None;
        while clock::now().since(down) < Duration::from_millis(1500) {
            let front = front::now();
            theirs = theirs.or(Some(front.since).filter(|_| front.app == Some(form.theirs.into())));
            std::thread::park_timeout(Duration::from_millis(1));
        }
        let (is, record) = (form::front(), front::now());
        before += usize::from(theirs.is_some_and(|came| came > down));
        wrong += usize::from(is != Some(form.run) || record.theirs != Some(form.run.into()));
        println!(
            "       theirs came {:?} after the click, then {is:?} in front, {record:?}",
            theirs.map(|t| t.since(down))
        );
    }
    println!("       in {before} rounds theirs came after the click");
    assert_eq!(wrong, 0, "the form is {}, theirs {}", form.run, form.theirs);
    assert!(before > 0, "it was never clicked before theirs came, so this shows nothing");
}
