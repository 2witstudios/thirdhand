//! What comes back to a question: only what shows that it is the person's is one.

use serde_json::Value;

use crate::question::KEY;

/// Why there is none.
const UNANSWERED: &str = "dev.purepoint/unanswered";
/// Who gave an answer.
const ANSWERED_BY: &str = "dev.purepoint/answered-by";

/// How far a yes reaches. One that the question didn't offer is no answer to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    /// Yes, this once.
    Once,
    /// Yes, for all of this job.
    Job,
    /// Yes, and don't ask again.
    Always,
}

impl Word {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Word::Once => "once",
            Word::Job => "job",
            Word::Always => "always",
        }
    }
}

/// What came back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// The person said yes, this far.
    Yes(Word),
    /// The person said no. "Never" comes as this too: whoever showed the question keeps it, as the rule it brought.
    No,
    /// Neither. That allows nothing, and isn't a no by them.
    Unanswered(Why),
}

/// Why there is no answer from the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// The time was up.
    Timeout,
    /// Whatever asked was stopped, or something asked before it got no yes.
    Withdrawn,
    /// Their chat can't show a plan.
    Plan,
    /// The question had a mistake in it, which is ours.
    Invalid,
    /// The call had asked too much already.
    Limit,
    /// They couldn't be asked, or nothing shows that the answer is theirs.
    Nobody,
    /// A no came through a client that nothing vouches for.
    Refused,
    /// The computer was locked meanwhile.
    Locked,
}

impl Why {
    const ALL: [(Why, &'static str); 5] = [
        (Why::Timeout, "timeout"),
        (Why::Withdrawn, "withdrawn"),
        (Why::Plan, "plan"),
        (Why::Invalid, "invalid"),
        (Why::Limit, "limit"),
    ];

    /// What came back for it. A word that isn't known is no answer either.
    fn read(word: &Value) -> Why {
        Why::ALL.iter().find(|(_, w)| word == w).map_or(Why::Nobody, |(why, _)| *why)
    }

    /// What the agent hears, without a full stop.
    pub fn words(self) -> &'static str {
        match self {
            Why::Timeout => "The person was asked and didn't answer in time",
            Why::Withdrawn => "The question was withdrawn before the person answered it",
            Why::Plan => "The person's chat can't show a whole plan, so they weren't asked",
            Why::Invalid => "The person wasn't asked, because this tool made a mistake in the question",
            Why::Limit => "The person wasn't asked, because this call had asked too many questions already",
            Why::Nobody => "The person couldn't be asked",
            Why::Refused => "The person couldn't be asked, or said no",
            Why::Locked => "The computer was locked before this could be done",
        }
    }
}

/// What an answer that came through the client says. Only one with the person's name on it is theirs, and only what was
/// offered is one.
pub(crate) fn said(responses: &Value, offers: &[Word]) -> Answer {
    let answer = &responses[KEY];
    let person = answer["_meta"][ANSWERED_BY] == "person";
    match answer["action"].as_str() {
        Some("accept") if person => {
            let word = offers.iter().find(|w| answer["content"][KEY] == w.text());
            word.map_or(Answer::Unanswered(Why::Nobody), |w| Answer::Yes(*w))
        }
        Some("decline") if person => Answer::No,
        Some("cancel") => Answer::Unanswered(Why::read(&answer["_meta"][UNANSWERED])),
        _ => Answer::Unanswered(Why::Nobody),
    }
}
