use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// It came at 10 s. The times are when we looked, and when the last click and the last key were.
fn hands(at: u64, click: u64, key: u64) -> Hands {
    Hands { at: Moment(ms(at)), click: ms(at - click), key: ms(at - key) }
}

#[test]
fn it_is_theirs_once_they_click_or_begin_to_type_in_it() {
    let chose = |before, now| chose(Moment(ms(10_000)), before, now);
    let still = hands(10_400, 9_000, 9_000);
    assert!(!chose(still, hands(11_000, 9_000, 9_000)), "they did nothing");
    assert!(
        !chose(hands(10_000, 9_950, 0), hands(10_100, 9_950, 0)),
        "the click before it came was meant for their own"
    );
    assert!(!chose(hands(10_000, 0, 0), hands(10_100, 10_050, 0)), "nor can they have seen it so soon");
    assert!(chose(hands(10_100, 0, 0), hands(11_000, 10_400, 0)), "they clicked in what they saw");
    assert!(chose(still, hands(11_000, 9_000, 10_800)), "they saw it, and began to type");
    assert!(
        !chose(hands(10_400, 0, 10_390), hands(11_000, 0, 10_990)),
        "they went on typing, and didn't see it"
    );
    assert!(
        !chose(hands(10_100, 0, 9_000), hands(10_400, 0, 10_200)),
        "they began before they can have seen it"
    );
}

#[test]
fn a_dialog_of_macos_is_left_in_front() {
    assert!(macos_asks(Some("com.apple.UserNotificationCenter"), false), "an app has crashed");
    assert!(macos_asks(Some("com.apple.SecurityAgent"), false));
    assert!(
        !macos_asks(Some("com.apple.loginwindow"), false),
        "the app in front has ended, and no other came"
    );
    assert!(macos_asks(Some("com.apple.loginwindow"), true) && !macos_asks(None, false));
}

#[test]
fn finder_is_asked_for_only_if_nobody_has_the_front() {
    let login = Some("com.apple.loginwindow");
    let left = Front { since: Moment(ms(10_000)), ..Front::default() };
    let is = |front, at, system, clicked| nobody(front, Moment(ms(at)), system, ms(clicked));
    assert!(is(left, 11_500, login, 9_000), "their app has ended, and no other came");
    assert!(!is(left, 11_400, login, 9_000), "one may still come");
    assert!(!is(left, 19_000, login, 1_400), "one may still come by what they clicked");
    assert!(!is(left, 11_500, None, 9_000), "nothing is known of the front");
    assert!(!is(left, 11_500, Some("com.apple.SecurityAgent"), 9_000), "macOS asks something");
    assert!(!is(Front { theirs: Some(7), ..left }, 11_500, login, 9_000), "theirs is asked for elsewhere");
    assert!(!is(Front { app: Some(7), ..left }, 11_500, login, 9_000));
}

#[test]
fn the_app_they_went_on_in_is_theirs() {
    let (theirs, app, ticket) = (7, 8, Ticket(3));
    let front = {
        let mut record = record();
        let record = record.get_or_insert_default();
        let _ = record.came(theirs, Moment(ms(1_000)), Duration::MAX);
        record.behind(app, ticket, Moment(ms(60_000)));
        assert_eq!(record.came(app, Moment(ms(10_000)), Duration::MAX), Some(theirs));
        record.front()
    };
    kept(front);
    assert_eq!((now().app, now().theirs, now().by), (Some(app), Some(app), Who::Person));
}
