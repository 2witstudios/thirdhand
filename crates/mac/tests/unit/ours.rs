use super::*;

fn at(ms: u64) -> Option<Moment> {
    Some(Moment(Duration::from_millis(ms)))
}

#[test]
fn a_key_goes_only_to_a_window_that_the_person_wasnt_in_last() {
    let ours = Asked {
        ours: at(10_000),
        theirs: None,
        last: true,
        in_app: false,
        old: true,
        any: true,
        started: false,
    };
    let new = Asked { ours: None, last: false, old: false, ..ours };
    for (what, window, says) in [
        ("we used it last", ours, Ok(())),
        ("they were in it long before", Asked { theirs: at(7_000), in_app: true, ..ours }, Ok(())),
        (
            "they were in it just before our step",
            Asked { theirs: at(8_001), in_app: true, ..ours },
            Err(THEIRS),
        ),
        ("they were in it after us", Asked { theirs: at(12_000), in_app: true, ..ours }, Err(THEIRS)),
        ("they are in another one", Asked { in_app: true, ..ours }, Ok(())),
        (
            "we used another one since, and they were in the app",
            Asked { last: false, in_app: true, ..ours },
            Err(ANOTHER),
        ),
        ("we used another one since, and they weren't", Asked { last: false, ..ours }, Ok(())),
        ("a dialog that came, whenever that was", new, Ok(())),
        ("a dialog, and they were in the app", Asked { in_app: true, ..new }, Err(ANOTHER)),
        ("a window of theirs from before us", Asked { old: true, ..new }, Err(ANOTHER)),
        ("nothing was used", Asked { any: false, ..new }, Err(NOTHING)),
        ("we started the app", Asked { any: false, started: true, ..new }, Ok(())),
        (
            "we opened something in an app with a window of theirs",
            Asked { any: false, started: true, old: true, ..new },
            Err(ANOTHER),
        ),
    ] {
        assert_eq!(may(window), says, "{what}");
    }
}
