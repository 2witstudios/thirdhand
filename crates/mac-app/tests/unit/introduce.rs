use super::*;

#[test]
fn a_token_names_its_process() {
    let (here, _there) = std::os::unix::net::UnixStream::pair().unwrap_or_else(|e| unreachable!("{e}"));
    let token = peer(&here).unwrap_or_default();
    assert_eq!(number(&token), Some(std::process::id()));
}

fn no(why: &str, from_app: bool) -> Result<Token, No> {
    Err(No { why: why.to_owned(), from_app })
}

#[test]
fn a_daemon_hears_why_it_isnt_the_one() {
    let introduced = Introduced::default();
    let hears = |words: &str| assert!(introduced.why().contains(words), "{words}: {}", introduced.why());
    hears("hasn't introduced its daemon yet");
    introduced.keep(&no("the app is too old", true));
    hears("refused: the app is too old");
    introduced.keep(&Ok([1; 32]));
    hears("another daemon");
    assert!(introduced.is(&[1; 32]) && !introduced.is(&[2; 32]));
    // Whoever was vouched for stays so when the next isn't.
    introduced.keep(&no("the daemon is gone", true));
    hears("refused: the daemon is gone");
    assert!(introduced.is(&[1; 32]));
}

/// Any program can send an introduction. If it counted here, it would choose what the person reads.
#[test]
fn a_strangers_introduction_changes_nothing() {
    let introduced = Introduced::default();
    for kept in [no("the app is too old", true), Ok([1; 32])] {
        introduced.keep(&kept);
        let before = introduced.why();
        introduced.keep(&no("the sender", false));
        assert_eq!((introduced.why(), introduced.is(&[1; 32])), (before, kept.is_ok()));
    }
}
