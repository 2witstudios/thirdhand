//! What a client is told of a call that goes on.

use std::sync::mpsc::Sender;
use std::time::Duration;

use serde_json::Value;

use crate::Done;
use crate::question::Waiting;

/// How long whoever tells something waits for it to be told.
pub(crate) const NEWS: Duration = Duration::from_millis(100);

pub(crate) enum Tells {
    /// A question for its user.
    Asks(Reply),
    /// That one is asked elsewhere, why, and for how long. Whoever waits for this hears when it was told.
    Elsewhere { count: News, why: Option<&'static str>, most: Duration, told: Sender<()> },
    /// That the question with this ID is over, and what ended it: `time`, `stopped`, `locked`, `window` or `phone`. One
    /// that phones have is told of in any case, and whoever waits for this hears when it was. For any other it is said only
    /// if no request is there to be told.
    Ended(String, &'static str, Option<Sender<()>>),
}

/// By what a client knows news of a request, and how many there were with this one.
pub(crate) type News = (Value, u64);

/// Something to send for a tool.
pub(crate) enum Reply {
    Done { waiting: Waiting, done: Done },
    Ask { waiting: Waiting, result: Value },
}
