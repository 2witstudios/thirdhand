use super::*;

/// On the list for the first release: the number of the first PurePoint with #803 and an environment of the daemon's
/// own. Whoever fills it in finds this.
#[test]
fn no_version_of_purepoint_is_trusted_yet_and_one_will_be_a_whole_number() {
    let whole = |v: &str| v.split('.').count() == 3 && v.split('.').all(|n| n.parse::<u32>().is_ok());
    assert!(SINCE.is_none_or(whole));
    assert!(whole("0.22.0") && !whole("0.22") && !whole("0.22.0-beta"));
}

#[test]
fn nobody_is_vouched_for_who_wasnt_introduced() {
    let callers = Callers(Some(Introduced::default()));
    for token in [None, Some([0; 32])] {
        let known = callers.is(&Peer { process: Some(1), token }, "PurePoint");
        assert!(!known.speaks_for_person && known.caller.layers.len() == 1);
    }
    assert!(!Callers(None).is(&Peer::default(), "").speaks_for_person);
}
