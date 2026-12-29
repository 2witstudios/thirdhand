//! Keys of the person's while an app has the front from us.

use super::*;
use hands::What;

/// Presses the letter A as from the hardware, and says when. If held, macOS gets it only so long after it was made.
pub(super) fn letter(held: u64) -> Moment {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let keys = [true, false].map(|down| CGEvent::new_keyboard_event(source.as_deref(), 0, down));
    if held > 0 {
        pause(held);
    }
    let at = clock::now();
    keys.iter().for_each(|key| CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref()));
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
    letter(0);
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

/// One that comes while the app has the front is told with its own time, and at once. None that comes before or after is, also if it was made
/// while the app had the front and macOS got it 120 ms late: then it goes to their app. So it is told if the form got it, and only then.
/// Its time is macOS's own, which is after it was posted and before the form had it, however slow the machine is: on macOS 15 it was once
/// 19 ms after the post.
pub(super) fn told(form: &Form) {
    let mac = Mac::default();
    let app = mac.find(&form.run.to_string()).unwrap();
    let went = |until| {
        let heard = mac.events(&app, until).into_iter();
        heard.filter(|e| e.what == What::KeyWent).map(|e| e.at).collect::<Vec<_>>()
    };
    for _ in 0..10 {
        for when in ["before", "during", "after", "held back", "never"] {
            went(clock::now());
            let mut pressed = (when == "before").then(|| letter(0));
            pause(60);
            let from = clock::now();
            let got = |which| form.told_by(which).iter().filter(|t| *t == "a letter").count();
            let (mut told, was) = (Vec::new(), [got(0), got(1)]);
            assert!(lend(form));
            if when == "during" {
                pause(20);
                pressed = Some(letter(0));
                pause(20);
                told = went(clock::now());
                assert_eq!(told.len(), 1, "it has the front still");
            }
            let held = (when == "held back").then(|| std::thread::spawn(|| letter(120)));
            give_back(form.theirs);
            let back = clock::now();
            if when == "after" {
                pause(5);
                pressed = Some(letter(0));
            }
            if let Some(held) = held {
                pressed = Some(held.join().unwrap());
            }
            while clock::now().since(back) < Duration::from_millis(650) {
                told.extend(went(clock::now() + Duration::from_millis(5)));
            }
            println!("       a key {when}: at {pressed:?}, lent from {from:?} to {back:?}, told {told:?}");
            let got = [got(0) - was[0], got(1) - was[1]];
            println!("       the form got {}, their app {}", got[0], got[1]);
            assert_eq!(told.len(), got[0], "a key {when}");
            assert_eq!(got[0], usize::from(when == "during"), "a key {when}");
            for at in told {
                let came =
                    form.told_by(0).iter().rev().find_map(|t| t.strip_prefix("it came at ")?.parse().ok());
                let came = Moment(Duration::from_secs_f64(came.unwrap()));
                let (posted, off) = (pressed.unwrap(), Duration::from_millis(5));
                println!(
                    "       told {:?} after the post, {:?} before the form had it",
                    at.since(posted),
                    came.since(at)
                );
                assert!(
                    at + off >= posted && at <= came + off,
                    "posted {posted:?}, told {at:?}, there {came:?}"
                );
            }
        }
    }
}
