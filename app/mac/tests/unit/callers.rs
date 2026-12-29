use super::*;

/// On the list for the first release: the number of the first PurePoint with #803 and an environment of the daemon's
/// own. Whoever fills it in finds this.
#[test]
fn no_version_of_purepoint_is_trusted_yet_and_one_will_be_a_whole_number() {
    let whole = |v: &str| v.split('.').count() == 3 && v.split('.').all(|n| n.parse::<u32>().is_ok());
    assert!(SINCE.is_none_or(whole));
    assert!(whole("0.22.0") && !whole("0.22") && !whole("0.22.0-beta"));
}

fn callers(introduced: Result<Introduced, String>) -> Callers {
    Callers { daemon: Wanted::from_team("ABCDE12345", DAEMON, ""), introduced }
}

#[test]
fn nobody_is_vouched_for_who_wasnt_introduced() {
    let known = callers(Ok(Introduced::default()));
    for token in [None, Some([0; 32])] {
        let known = known.is(&Peer { process: Some(1), token }, "PurePoint");
        assert!(!known.speaks_for_person && known.caller.layers.len() == 1);
    }
    assert!(!callers(Err(String::new())).is(&Peer::default(), "").speaks_for_person);
}

/// Whether anyone was introduced, and what became of it, is nothing for a program that isn't PurePoint's daemon.
#[test]
fn a_stranger_hears_only_that_it_is_one() {
    let stranger = Strangers.why(&Peer::default());
    let (here, _there) = std::os::unix::net::UnixStream::pair().unwrap_or_else(|e| unreachable!("{e}"));
    for callers in [callers(Ok(Introduced::default())), callers(Err("no version".to_owned()))] {
        for token in [None, Some([0; 32]), introduce::peer(&here)] {
            assert_eq!(callers.why(&Peer { process: Some(1), token }), stranger);
        }
        assert_ne!(callers.says(Ok(true)), stranger);
    }
}

#[test]
fn purepoints_daemon_hears_what_is_missing() {
    assert_eq!(callers(Err("no version".to_owned())).says(Ok(true)), "no version");
    let waits = callers(Ok(Introduced::default())).says(Ok(true));
    assert!(
        waits.starts_with("PurePoint's app hasn't introduced its daemon yet. Opening PurePoint"),
        "{waits}"
    );
    // PurePoint's chat shows no more of it.
    assert!(waits.ends_with("what to do") && waits.chars().count() <= 300, "{waits}");
    // A copy that was built here has no team to know anyone by, and says so of itself.
    let unsigned = Callers { daemon: Err("not signed".to_owned()), introduced: Err("not signed".to_owned()) };
    assert_eq!(unsigned.why(&Peer::default()), "not signed");
}
