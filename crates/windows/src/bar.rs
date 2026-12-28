//! A browser's own fields: the address bar, the one that searches the page, and whatever else is not in the page. The person often
//! leaves the cursor in one, with an address half typed, and Return would open that. So a key goes there only if the agent
//! itself put the cursor there. Whether the person used the window since, the rule for keys asks anyway.

use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::channel;

use engine::guard::Permit;
use engine::hands::{Action, Moment};

use crate::session::Session;
use crate::uia::{self, Cursor};
use crate::{No, clock, desk};

const THEIRS: No = No::Cannot(
    "the cursor is in the browser's own field, where the person may have been typing, so nothing was pressed. `type` and clicks in the page still work, and so does a window of your own",
);

#[derive(Default)]
pub(crate) struct Own {
    /// What each agent put the cursor in, by its window and its number in the system.
    fields: HashMap<u64, (isize, Vec<i32>)>,
    /// The windows that were there before each agent's last action.
    before: HashMap<u64, BTreeSet<u64>>,
}

impl Own {
    /// This was done for the agent, and these windows were there before it.
    pub(crate) fn did(s: &mut Session, permit: &Permit, open: Option<BTreeSet<u64>>, until: Moment) {
        let (action, whose) = (permit.action(), s.facts.whose);
        let field = match action {
            // To come forward is nothing done.
            Action::Front => return,
            // Its own key can have brought the cursor there.
            Action::Keys(..) => desk::front()
                .filter(|w| browser(*w) && s.in_front())
                .and_then(|w| Some((w, cursor(until)?.number))),
            _ => action
                .control()
                .and_then(|c| s.nodes.get(&c.id))
                .map(|n| (desk::root(n.host), n.element.number_in_system())),
        };
        match field {
            Some(field) => s.own.fields.insert(whose, field),
            None => s.own.fields.remove(&whose),
        };
        match open {
            Some(open) => s.own.before.insert(whose, open),
            None => s.own.before.remove(&whose),
        };
    }

    /// Whether a key of the agent's may go to what has the cursor in this window. Asked of Windows, as a page says that a field of
    /// its own has the focus also while the address bar does.
    pub(crate) fn may(s: &Session, window: isize, until: Moment) -> Result<(), No> {
        let (own, whose) = (&s.own, s.facts.whose);
        // One that came with what the agent did, such as a page's question.
        let new = own.before.get(&whose).is_some_and(|b| !b.contains(&(window as u64)));
        if !browser(window) || new {
            return Ok(());
        }
        let at = cursor(until).ok_or(No::UNTOLD)?;
        let mine = own.fields.get(&whose).is_some_and(|f| *f == (window, at.number));
        if at.in_page || mine { Ok(()) } else { Err(THEIRS) }
    }
}

fn browser(window: isize) -> bool {
    desk::class(window).starts_with("Chrome_WidgetWin")
}

/// Asked on another thread: a browser can stop answering halfway.
fn cursor(until: Moment) -> Option<Cursor> {
    let (tell, told) = channel();
    std::thread::spawn(move || tell.send(uia::cursor()));
    told.recv_timeout(clock::left(until)).ok()?
}
