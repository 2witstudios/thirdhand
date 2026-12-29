use super::*;

#[test]
fn a_token_names_its_process() {
    let (here, _there) = std::os::unix::net::UnixStream::pair().unwrap_or_else(|e| unreachable!("{e}"));
    let token = peer(&here).unwrap_or_default();
    assert_eq!(number(&token), Some(std::process::id()));
}

const LONG: Duration = Duration::from_secs(20);

#[test]
fn a_daemon_whose_call_is_here_before_its_introduction_is_waited_for() {
    let (introduced, daemon, from) = (Introduced::default(), [7; 32], Instant::now());
    std::thread::scope(|s| {
        // Two of its agents ask at once.
        let calls = [0; 2].map(|_| s.spawn(|| introduced.comes(&daemon, || true, &|| false, LONG)));
        s.spawn(|| {
            std::thread::park_timeout(Duration::from_millis(200));
            introduced.keep(&Ok(daemon));
        });
        assert!(calls.map(|c| c.join().ok()) == [Some(true); 2]);
    });
    assert!(
        introduced.is(&daemon) && from.elapsed() < LONG / 2,
        "it waited to the end: {:?}",
        from.elapsed()
    );
}

#[test]
fn nobody_else_is_waited_for_and_nobody_twice() {
    let (introduced, from, short) = (Introduced::default(), Instant::now(), Duration::from_millis(60));
    assert!(!introduced.comes(&[1; 32], || false, &|| false, LONG));
    assert!(!introduced.comes(&[7; 32], || true, &|| false, short));
    assert!(!introduced.comes(&[7; 32], || true, &|| false, LONG), "waited for already");
    // Another one that is introduced meanwhile doesn't make it the one.
    introduced.keep(&Ok([2; 32]));
    assert!(!introduced.comes(&[3; 32], || true, &|| false, short));
    assert!(from.elapsed() >= short * 2 && from.elapsed() < LONG / 2);
}

#[test]
fn a_stop_ends_the_wait() {
    let (introduced, from) = (Introduced::default(), Instant::now());
    let over = || from.elapsed() > Duration::from_millis(100);
    assert!(!introduced.comes(&[7; 32], || true, &over, LONG));
    assert!(from.elapsed() < LONG / 2);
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
