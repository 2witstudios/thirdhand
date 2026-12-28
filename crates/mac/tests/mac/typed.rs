//! Keys of the person's while an app has the front from us.

use super::*;
use hands::What;

/// Presses the letter A as from the hardware, and says when.
fn letter() -> Moment {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let at = clock::now();
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
    at
}

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// The app ends right after a key, as a Space on its button Quit does it. The key is told, and first.
pub(super) fn before_the_end(form: &Form) {
    let mac = Mac::default();
    let app = mac.find(&form.run.to_string()).unwrap();
    mac.events(&app, clock::now());
    assert!(lend(form));
    letter();
    signal("-KILL", form.run);
    let mut told = Vec::new();
    form::wait("its end", || {
        told.extend(mac.events(&app, clock::now() + Duration::from_millis(5)).into_iter().map(|e| e.what));
        told.contains(&What::Quit).then_some(())
    });
    println!("       told {told:?}");
    let at = |what| told.iter().position(|t| *t == what);
    assert!(at(What::KeyWent).is_some_and(|key| Some(key) < at(What::Quit)), "{told:?}");
}

/// One that comes while the app has the front is told with its own time, and at once. None that comes before or after is, and it is never said
/// which one it was or how many.
pub(super) fn told(form: &Form) {
    let mac = Mac::default();
    let app = mac.find(&form.run.to_string()).unwrap();
    let went = |until| {
        let heard = mac.events(&app, until).into_iter();
        heard.filter(|e| e.what == What::KeyWent).map(|e| e.at).collect::<Vec<_>>()
    };
    for _ in 0..10 {
        for when in ["before", "during", "after", "never"] {
            went(clock::now());
            let mut pressed = (when == "before").then(letter);
            pause(60);
            let from = clock::now();
            let mut told = Vec::new();
            assert!(lend(form));
            if when == "during" {
                pause(20);
                pressed = Some(letter());
                pause(20);
                told = went(clock::now());
                assert_eq!(told.len(), 1, "it has the front still");
            }
            give_back(form.theirs);
            let back = clock::now();
            if when == "after" {
                pause(5);
                pressed = Some(letter());
            }
            while clock::now().since(back) < Duration::from_millis(650) {
                told.extend(went(clock::now() + Duration::from_millis(5)));
            }
            println!("       a key {when}: at {pressed:?}, lent from {from:?} to {back:?}, told {told:?}");
            assert_eq!(told.len(), usize::from(when == "during"), "a key {when}");
            for at in told {
                let off = at.since(pressed.unwrap()).max(pressed.unwrap().since(at));
                assert!(off < Duration::from_millis(10), "{off:?} from its own time");
            }
        }
    }
}
