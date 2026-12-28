//! When a key of an agent's may go into a field of the browser's own: only if the agent put the cursor there.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use engine::claims::{BAR, Claim, Cursor, InUse, Own, THEIRS};
use engine::hands::Moment;

const A: u64 = 1;
const B: u64 = 2;
/// The address bar of the window A, and the field that finds in its page.
const ADDRESS: Own = Own { window: A, within: A, field: 10 };
const FIND: Own = Own { window: A, within: A, field: 11 };
/// The field in a page's question, which is a dialog of A.
const PROMPT: Own = Own { window: A, within: 7, field: 12 };

fn at(s: u64) -> Moment {
    Moment(std::time::Duration::from_secs(s))
}

/// A browser with these windows, to which the agent came.
fn came(open: &[u64]) -> Claim {
    Claim::new(at(100), open.iter().copied().collect())
}

fn begins(claim: &mut Claim, open: &[u64]) {
    claim.now(&open.iter().copied().collect::<BTreeSet<_>>());
}

#[test]
fn the_persons_text_in_the_address_bar_gets_no_key() {
    let mut claim = came(&[A]);
    assert_eq!(claim.may_in(ADDRESS), Err(BAR), "nothing used");
    claim.used(Some(A), None, at(110));
    assert_eq!(
        claim.may_in(ADDRESS),
        Err(BAR),
        "a field in the page used, and the cursor is where the person left it"
    );
    begins(&mut claim, &[A]);
    assert_eq!(claim.may_in(ADDRESS), Err(BAR), "nor in a later step");
}

#[test]
fn a_field_that_the_agent_used_last_is_its_own() {
    let mut claim = came(&[A, B]);
    claim.used(Some(A), Some(ADDRESS), at(110));
    assert_eq!(claim.may_in(ADDRESS), Ok(()));
    assert_eq!(claim.may_in(FIND), Err(BAR), "only that very field");
    claim.used(Some(B), None, at(120));
    assert_eq!(claim.may_in(ADDRESS), Ok(()), "something in another window takes nothing from it");
    claim.used(Some(A), None, at(130));
    assert_eq!(claim.may_in(ADDRESS), Err(BAR), "its last use there was in the page");
}

#[test]
fn a_field_to_which_its_own_key_brought_the_cursor_is_its_own() {
    let mut claim = came(&[A]);
    claim.used(Some(A), None, at(110));
    claim.sends(A, None, false);
    assert_eq!(claim.may_in(ADDRESS), Err(BAR), "a letter for the page brings the cursor nowhere");
    claim.sends(A, None, true);
    for _ in 0..3 {
        begins(&mut claim, &[A]);
        assert_eq!(claim.may_in(ADDRESS), Ok(()), "and stays so while it types there");
        claim.sends(A, Some(ADDRESS), false);
    }
    claim.sends(A, Some(ADDRESS), true);
    assert_eq!(claim.may_in(FIND), Ok(()), "a command there brought it on to another one");
    claim.sends(A, Some(FIND), false);
    assert_eq!(claim.may_in(FIND), Ok(()));
    // The person's use in between is for `may`, which is asked too.
    let person = |_: Option<u64>, since: Moment| since < at(125);
    assert_eq!(claim.may(InUse::Window(A), Cursor::InText, person), Err(THEIRS));
    claim.used(Some(A), None, at(130));
    assert_eq!(claim.may_in(FIND), Err(BAR));
}

#[test]
fn a_key_to_another_window_brought_nothing_here() {
    let mut claim = came(&[A, B]);
    claim.used(Some(A), None, at(105));
    claim.used(Some(B), None, at(110));
    claim.sends(B, None, true);
    assert_eq!(claim.may_in(ADDRESS), Err(BAR));
}

#[test]
fn a_dialog_that_came_by_the_agents_action_is_its_own() {
    let mut claim = came(&[A]);
    claim.used(Some(A), None, at(110));
    begins(&mut claim, &[A, 7]);
    assert_eq!(claim.may_in(PROMPT), Ok(()), "a page's question after its click");
    for commands in [false, true] {
        claim.sends(A, Some(PROMPT), commands);
        begins(&mut claim, &[A, 7]);
        assert_eq!(claim.may_in(PROMPT), Ok(()), "and after its first letter");
        assert_eq!(claim.may_in(ADDRESS), Err(BAR), "where the cursor is back once that is answered");
    }
    // It was open as the agent came, or before what it did last.
    let mut late = came(&[A, 7]);
    assert_eq!(late.may_in(PROMPT), Err(BAR));
    late.used(Some(A), None, at(110));
    assert_eq!(late.may_in(PROMPT), Err(BAR));
}

#[test]
fn in_a_browser_that_the_agent_started_every_field_is_its_own() {
    let mut claim = Claim::new(at(100), BTreeSet::new());
    claim.opens(BTreeSet::new());
    begins(&mut claim, &[A]);
    assert_eq!(claim.may_in(ADDRESS), Ok(()));
    // But not after it chose something in the page: then the person can have gone to the bar before that.
    claim.used(Some(A), None, at(110));
    assert_eq!(claim.may_in(ADDRESS), Err(BAR));
}

#[test]
fn a_window_that_closed_and_another_agent_end_it() {
    let own = || {
        let mut claim = came(&[A]);
        claim.used(Some(A), Some(ADDRESS), at(110));
        claim.sends(A, Some(ADDRESS), true);
        claim
    };
    let (mut closed, mut another, mut gone) = (own(), own(), own());
    closed.closed();
    assert_eq!(closed.may_in(ADDRESS), Err(BAR), "the bar of the tab that is there now");
    another.another();
    assert_eq!(another.may_in(ADDRESS), Err(BAR));
    assert_eq!(another.may_in(PROMPT), Err(BAR), "a question that the other one's click brought");
    begins(&mut gone, &[B]);
    begins(&mut gone, &[A, B]);
    gone.used(Some(B), None, at(120));
    assert_eq!(gone.may_in(ADDRESS), Err(BAR), "the same number, given to another window");
}

#[test]
fn only_its_own_doing_there_is_worth_the_front_if_nothing_is_named() {
    let mut claim = came(&[A, B]);
    assert!(!claim.may_have_put(A), "nothing used");
    claim.used(Some(A), None, at(110));
    assert!(!claim.may_have_put(A), "a field in the page");
    claim.sends(A, None, true);
    assert!(claim.may_have_put(A), "its command there, such as the one for the address bar");
    assert!(!claim.may_have_put(B), "but in no other window");
    claim.sends(A, None, false);
    assert!(!claim.may_have_put(A), "a letter after that, which went to a page");
    claim.used(Some(A), Some(ADDRESS), at(120));
    assert!(claim.may_have_put(A), "the field itself");
    claim.sends(A, Some(ADDRESS), true);
    begins(&mut claim, &[A, B, 3]);
    assert!(claim.may_have_put(3), "a window that its command opened");
    claim.another();
    assert!(!claim.may_have_put(A), "another agent did something since");
    assert!(!claim.may_have_put(3));
    claim.sends(A, Some(ADDRESS), true);
    claim.closed();
    assert!(!claim.may_have_put(A), "it closed something");
}
