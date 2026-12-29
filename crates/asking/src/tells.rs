//! What a client is told of a use of a tool.

use std::sync::mpsc::Sender;
use std::time::Duration;

use serde_json::Value;

use crate::Done;
use crate::question::Waiting;

/// By what a client knows news of a request, and how many there were with this one.
pub(crate) type News = (Value, u64);

/// Something to send for a tool.
pub(crate) enum Reply {
    Done { waiting: Waiting, done: Done },
    Ask { waiting: Waiting, result: Value },
}

/// What a client is told of a call that goes on.
pub(crate) enum Tells {
    /// A question for its user.
    Asks(Reply),
    /// That one is asked elsewhere, why, and for how long. Whoever waits for this hears when it was told.
    Elsewhere { count: News, why: Option<&'static str>, most: Duration, told: Sender<()> },
    /// That the question with this `id` ended or rests, and how, if no request waits for that.
    Ended(String, How),
}

/// How a question went on that no request waits for.
#[derive(Clone, Copy, Debug)]
pub(crate) enum How {
    /// The person didn't answer it in all its time.
    Time,
    /// They stopped everything, or its call ended.
    Stopped,
    /// It waits until they open it.
    Rests,
}

impl How {
    pub(crate) fn word(self) -> &'static str {
        match self {
            How::Time => "time",
            How::Stopped => "stopped",
            How::Rests => "rests",
        }
    }
}
