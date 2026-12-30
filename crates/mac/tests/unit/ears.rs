use std::time::Duration;

use super::*;

#[test]
fn a_wait_ends_with_the_bell_or_on_time() {
    // This process runs, though AppKit counts it among no apps. No process has the other number.
    let own = Ears::new(std::process::id().cast_signed());
    assert!(take(own.key(), clock::now()).is_empty());
    let ears = Ears::new(i32::MAX);
    let from = clock::now();
    let heard = take(ears.key(), from + Duration::from_secs(5));
    assert_eq!(heard.iter().map(|e| e.what).collect::<Vec<_>>(), [What::Quit]);
    assert!(wait(from + Duration::from_millis(30), || None::<()>).is_none());
    assert!(clock::now().since(from) >= Duration::from_millis(30));
    std::thread::scope(|s| {
        let (tell, told) = std::sync::mpsc::channel();
        s.spawn(move || {
            let _ = tell.send(7);
            ring();
        });
        assert_eq!(wait(from + Duration::from_secs(5), || told.try_recv().ok()), Some(7));
    });
    assert!(clock::now().since(from) < Duration::from_secs(4));
}

#[test]
fn of_many_changes_the_first_and_the_last_are_kept() {
    let mut heard = Heard { pid: 0, events: Vec::new(), opened: 0 };
    (0..5).for_each(|_| heard.note(What::Changed));
    heard.note(What::Quit);
    assert_eq!(heard.events.len(), 3);
    assert!(heard.events[0].at < heard.events[1].at);
}

/// It is told with what the app says next, and to nobody else.
#[test]
fn what_we_know_of_an_app_is_told_once_and_only_of_that_app() {
    let me = std::process::id().cast_signed();
    let (ears, others) = (Ears::new(me), Ears::new(me));
    ears.tell(What::LeaveUnheard);
    let told = |ears: &Ears| take(ears.key(), clock::now()).iter().map(|e| e.what).collect::<Vec<_>>();
    assert_eq!(told(&ears), [What::LeaveUnheard]);
    assert!(told(&ears).is_empty() && told(&others).is_empty());
}
