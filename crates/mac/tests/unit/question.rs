use objc2_core_foundation::CGSize;

use super::*;

const START: Moment = Moment(Duration::from_secs(100));

fn later(ms: u64) -> Moment {
    START + Duration::from_millis(ms)
}

/// Buttons 100 wide, 10 apart.
/// What the server calls it.
const LONGER: &str = "Allow until it closes";

fn buttons(longer: bool) -> Buttons {
    let all = offered(longer.then_some(LONGER)).into_iter().zip(0u8..).map(|((answer, name), n)| {
        let left = f64::from(n) * 110.0;
        (answer, name, CGRect::new(CGPoint::new(left, 0.0), CGSize::new(100.0, 30.0)))
    });
    let mut b = Buttons::new(all.collect(), START);
    b.focus(true, START);
    b
}

/// Beside all buttons.
const AWAY: CGPoint = CGPoint::new(5000.0, 500.0);

fn click(b: &mut Buttons, x: f64, good: bool, ms: u64) -> Option<Pressed> {
    let at = CGPoint::new(x, 10.0);
    b.pointer(AWAY, later(ms));
    assert_eq!(b.mouse(true, at, good, later(ms)), None, "it is pressed when the button comes up");
    b.mouse(false, at, good, later(ms + 50))
}

/// A window that tells something, with all three.
#[test]
fn only_the_last_button_is_pressed_without_choosing_it() {
    let all = [(Pressed::Once, "Lead"), (Pressed::Longer, "Also"), (Pressed::Dont, "Close")];
    let all = all.map(|(answer, name)| (answer, name, CGRect::new(AWAY, CGSize::new(1.0, 1.0))));
    for key in [Key::Return, Key::Escape, Key::Space] {
        let mut b = Buttons::new(all.to_vec(), START);
        b.focus(true, START);
        assert_eq!(b.key(key, true, later(1000)), Some(Pressed::Dont), "{key:?}");
    }
}

/// The person can't have said no to it, nor been slow.
#[test]
fn one_that_never_had_its_turn_was_seen_by_nobody() {
    assert_eq!(confirm("Let an agent?", "Do this.", None, &|| true), Pressed::Unseen);
}

/// The longest names there are, for each window.
#[test]
fn the_buttons_fit_beside_each_other() {
    for names in [
        ["Don’t allow", "Allow once", LONGER],
        ["Open System Settings", "Stop agents", "Not Now"],
        ["", "Let agents go on", "OK"],
    ] {
        let wide = names.map(|name| words::measure(name, panel::WIDTH, &words::plain()).width + 28.0);
        let all = wide.iter().sum::<f64>() + 20.0;
        assert!(all <= panel::WIDTH - 2.0 * panel::MARGIN, "{names:?}: {all}");
    }
}

const KEYS: [Key; 6] =
    [Key::Return, Key::Escape, Key::Space, Key::Tab { back: false }, Key::Tab { back: true }, Key::Other];

#[test]
fn a_longer_yes_is_there_only_if_it_is_offered() {
    let once = [(Pressed::Dont, "Don’t allow"), (Pressed::Once, "Allow once")];
    assert_eq!(offered(None), once);
    assert_eq!(
        offered(Some("Allow for this job")),
        [once[0], once[1], (Pressed::Longer, "Allow for this job")]
    );
}

#[test]
fn only_its_own_button_gives_that_yes() {
    for offer in [false, true] {
        for x in 0..400u16 {
            let own = offer && (220..320).contains(&x);
            let said = click(&mut buttons(offer), x.into(), true, 1000);
            assert_eq!(said == Some(Pressed::Longer), own, "{offer} at {x}: {said:?}");
        }
    }
    // By keys: any four of them, in any order. Space has to come while that button is chosen.
    for n in 0..KEYS.len().pow(4) {
        let mut b = buttons(true);
        for place in 0..4u32 {
            let key = KEYS[n / KEYS.len().pow(place) % KEYS.len()];
            let own = key == Key::Space && b.chosen == 2;
            let said = b.key(key, true, later(1000 * (u64::from(place) + 1)));
            assert_eq!(said == Some(Pressed::Longer), own, "{key:?}: {said:?}");
            if said.is_some() {
                break;
            }
        }
    }
}

#[test]
fn return_and_escape_are_a_no_whatever_is_chosen() {
    for key in [Key::Return, Key::Escape] {
        for tabs in 0..4 {
            let mut b = buttons(true);
            for _ in 0..tabs {
                b.key(Key::Tab { back: false }, true, later(900));
            }
            assert_eq!(b.key(key, true, later(1000)), Some(Pressed::Dont));
        }
    }
    // Nothing is chosen but the no until the person chooses.
    assert_eq!(buttons(true).key(Key::Space, true, later(1000)), Some(Pressed::Dont));
}

#[test]
fn what_no_hand_did_does_nothing() {
    let mut b = buttons(true);
    for x in [10.0, 120.0, 230.0] {
        assert_eq!(click(&mut b, x, false, 1000), None);
    }
    for key in KEYS {
        assert_eq!(b.key(key, false, later(1000)), None);
    }
    assert_eq!((b.chosen, b.since), (0, START), "it doesn't choose or delay either");
    // One end by hand isn't enough.
    let on = CGPoint::new(120.0, 10.0);
    for (first, second) in [(true, false), (false, true)] {
        b.mouse(true, on, first, later(1000));
        assert_eq!(b.mouse(false, on, second, later(1050)), None);
    }
}

#[test]
fn a_click_begins_and_ends_on_one_button() {
    let mut b = buttons(true);
    b.pointer(AWAY, later(900));
    let at = |x| CGPoint::new(x, 10.0);
    for (from, to) in [(10.0, 230.0), (230.0, 120.0), (105.0, 230.0), (230.0, 500.0)] {
        b.mouse(true, at(from), true, later(1000));
        assert_eq!(b.mouse(false, at(to), true, later(1050)), None, "{from} to {to}");
    }
    assert_eq!(b.mouse(false, at(230.0), true, later(1100)), None, "it never went down");
}

#[test]
fn it_has_to_stand_for_a_while_first() {
    let mut b = buttons(true);
    assert_eq!(click(&mut b, 120.0, true, 600), None);
    assert_eq!(b.key(Key::Return, true, later(600)), None);
    // Someone goes on typing.
    assert_eq!(b.key(Key::Other, true, later(1000)), None);
    assert_eq!(b.key(Key::Space, true, later(1600)), None);
    assert_eq!(b.key(Key::Return, true, later(1600)), None);
    assert_eq!(b.key(Key::Return, true, later(1701)), Some(Pressed::Dont));
    // Nor does a Tab that was on its way choose, and the Space after it is as early.
    let mut b2 = buttons(true);
    assert_eq!(b2.key(Key::Tab { back: false }, true, later(600)), None);
    assert_eq!(b2.key(Key::Space, true, later(1000)), None);
    assert_eq!(b2.key(Key::Space, true, later(1400)), Some(Pressed::Dont));
    // Something moved it between the two ends of a click.
    let on = CGPoint::new(120.0, 10.0);
    b.mouse(true, on, true, later(3000));
    b.again(later(3010));
    assert_eq!(b.mouse(false, on, true, later(3800)), None);
    assert_eq!(click(&mut b, 120.0, true, 3900), Some(Pressed::Once));
}

#[test]
fn a_button_that_came_up_under_the_pointer_takes_no_click_until_it_is_aimed_at() {
    let on = CGPoint::new(120.0, 10.0);
    let press = |b: &mut Buttons, ms| {
        b.mouse(true, on, true, later(ms));
        b.mouse(false, on, true, later(ms + 50))
    };
    for looked in [false, true] {
        let mut b = buttons(true);
        b.pointer(on, later(100));
        if looked {
            b.pointer(on, later(750));
        }
        assert_eq!((press(&mut b, 1000), press(&mut b, 3000)), (None, None));
        // Another button is one they moved to.
        b.pointer(CGPoint::new(230.0, 10.0), later(4000));
        assert_eq!(press(&mut b, 5000), Some(Pressed::Once));
    }
    // It came there just before they went live.
    let mut b = buttons(true);
    b.pointer(AWAY, later(650));
    assert_eq!(press(&mut b, 710), None);
    b.pointer(AWAY, later(800));
    assert_eq!(press(&mut b, 900), Some(Pressed::Once));
}

#[test]
fn nothing_counts_without_the_focus_nor_just_after_it_came() {
    let mut b = buttons(true);
    b.key(Key::Tab { back: false }, true, later(900));
    b.focus(false, later(1000));
    assert_eq!(click(&mut b, 120.0, true, 5000), None);
    for key in KEYS {
        assert_eq!(b.key(key, true, later(5000)), None, "{key:?}");
    }
    b.focus(true, later(6000));
    assert_eq!(b.chosen, 0, "it begins at the no");
    // The click that brought the focus isn't an answer.
    assert_eq!(click(&mut b, 120.0, true, 6010), None);
    assert_eq!(b.key(Key::Space, true, later(6700)), None);
    assert_eq!(click(&mut b, 120.0, true, 6701), Some(Pressed::Once));
}

#[test]
fn the_first_answer_stays() {
    let one = shared(None, false);
    comes_to(&one, Stand::Over(Pressed::Dont));
    comes_to(&one, Stand::Up);
    comes_to(&one, Stand::Over(Pressed::Longer));
    assert_eq!(wait(&one, &|| true), Pressed::Dont);
    assert_eq!(wait(&shared(None, false), &|| true), Pressed::Unseen, "it never came up");
    let up = shared(None, false);
    comes_to(&up, Stand::Up);
    assert_eq!(wait(&up, &|| true), Pressed::Nothing);
}

/// How long it stays is for `over` alone, which may ask where the focus is while the window waits.
#[test]
fn it_stays_until_it_is_over_and_says_whether_the_focus_is_in_it() {
    let one = shared(None, false);
    comes_to(&one, Stand::Up);
    assert!(!reached(), "no question of this thread is up");
    OWN.set(Some(Arc::clone(&one)));
    assert!(!reached());
    lock(&one.0).focused = true;
    // One that waits for its turn on another thread isn't the one they are in.
    assert!(!std::thread::spawn(reached).join().unwrap());
    let looks = std::cell::Cell::new(0);
    let left = || {
        looks.set(looks.get() + 1);
        lock(&one.0).focused = looks.get() < 5;
        !reached()
    };
    assert_eq!((wait(&one, &left), looks.get()), (Pressed::Nothing, 5));
    OWN.set(None);
}

#[test]
fn the_button_that_leads_somewhere_leaves_the_window_open() {
    use std::sync::atomic::AtomicUsize;
    static LED: AtomicUsize = AtomicUsize::new(0);
    let one = shared(
        Some(|| {
            LED.fetch_add(1, SeqCst);
        }),
        false,
    );
    comes_to(&one, Stand::Up);
    for times in 1..=3 {
        comes_to(&one, Stand::Over(Pressed::Once));
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while LED.load(SeqCst) < times && std::time::Instant::now() < end {
            std::thread::yield_now();
        }
        assert_eq!((LED.load(SeqCst), lock(&one.0).stand), (times, Stand::Up));
    }
    comes_to(&one, Stand::Over(Pressed::Dont));
    comes_to(&one, Stand::Over(Pressed::Once));
    assert_eq!(wait(&one, &|| false), Pressed::Dont);
    std::thread::park_timeout(Duration::from_millis(50));
    assert_eq!(LED.load(SeqCst), 3, "it does nothing once the window is over");
}

/// Its no is the last button, and still the one that is chosen first.
#[test]
fn a_window_that_tells_something_begins_at_its_last_button() {
    let at = |n: f64| CGRect::new(CGPoint::new(n * 110.0, 0.0), CGSize::new(100.0, 30.0));
    let all = vec![(Pressed::Once, "Open System Settings", at(0.0)), (Pressed::Dont, "Not Now", at(1.0))];
    let mut b = Buttons::new(all, START);
    b.focus(true, START);
    for key in [Key::Return, Key::Escape, Key::Space] {
        assert_eq!(b.key(key, true, later(1000)), Some(Pressed::Dont), "{key:?}");
    }
    assert_eq!(click(&mut b, 10.0, true, 2000), Some(Pressed::Once));
    b.key(Key::Tab { back: false }, true, later(3000));
    assert_eq!(b.key(Key::Space, true, later(3100)), Some(Pressed::Once));
}

#[test]
fn a_window_is_up_from_when_it_is_there_until_it_is_over() {
    let one = shared(None, false);
    assert!(!is_up(), "this thread asks nothing");
    OWN.set(Some(Arc::clone(&one)));
    assert!(!is_up(), "the main thread hasn't put it up yet");
    comes_to(&one, Stand::Up);
    assert!(is_up());
    assert!(!std::thread::spawn(is_up).join().unwrap(), "it is another thread's");
    comes_to(&one, Stand::Over(Pressed::Dont));
    assert!(!is_up());
    OWN.set(None);
}

/// Asks for the turn on a thread of its own, and writes its name down when it has it. It goes on until it is told to end.
/// Whoever `gives_way` comes back once more, right after another waits.
fn stands(name: &'static str, gives_way: bool, book: &Arc<Mutex<Vec<&'static str>>>) -> Arc<AtomicBool> {
    let (ends, book, before) = (Arc::new(AtomicBool::new(false)), Arc::clone(book), lock(&LINE).0.len());
    let ended = Arc::clone(&ends);
    std::thread::spawn(move || {
        for again in [gives_way, false] {
            let over = || ended.load(SeqCst);
            let Some(_turn) = turn(&over) else { return lock(&book).push("gave up") };
            lock(&book).push(name);
            let one = shared(None, false);
            OWN.set(Some(Arc::clone(&one)));
            comes_to(&one, Stand::Up);
            assert_eq!(wait(&one, &|| over() || again && awaited()), Pressed::Nothing);
            if !again {
                return;
            }
        }
    });
    soon(|| lock(&LINE).0.len() > before);
    ends
}

fn soon(so: impl Fn() -> bool) {
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !so() {
        assert!(std::time::Instant::now() < end, "not within 5 s");
        std::thread::yield_now();
    }
}

/// All in one, since there is one line for the whole program.
#[test]
fn the_window_goes_round_in_the_order_they_came() {
    let book = Arc::new(Mutex::new(Vec::new()));
    let told = |all: &[&str]| soon(|| *lock(&book) == all);
    let first = stands("first", false, &book);
    told(&["first"]);
    let [middle, last] = ["middle", "last"].map(|name| stands(name, false, &book));
    middle.store(true, SeqCst);
    told(&["first", "gave up"]);
    first.store(true, SeqCst);
    told(&["first", "gave up", "last"]);
    last.store(true, SeqCst);
    soon(|| lock(&LINE).0.is_empty());

    // The window of an opening makes room for a question. It asks again at once, and comes after the question all the same.
    lock(&book).clear();
    let opened = stands("opened", true, &book);
    told(&["opened"]);
    assert!(!awaited(), "this thread has no window");
    let question = stands("question", false, &book);
    told(&["opened", "question"]);
    soon(|| lock(&LINE).0.len() == 2);
    question.store(true, SeqCst);
    told(&["opened", "question", "opened"]);
    opened.store(true, SeqCst);
    soon(|| lock(&LINE).0.is_empty());

    // Settled while it waited, it isn't shown any more.
    let asked = std::cell::Cell::new(0);
    let settled = || {
        asked.set(asked.get() + 1);
        assert!(!is_up() && !awaited());
        true
    };
    assert!(turn(&settled).is_none());
    assert_eq!((asked.get(), lock(&LINE).0.len()), (1, 0));
}
