//! What becomes of the name of a file that the person has half written when the agent clicks another file or one of the window's own two
//! buttons, writes into the search field or opens a file, and when the person clicks, to compare with. A round that doesn't show what it is about is red.

use engine::guard::{Ask, Question, Said};
use hands::{Action, Answer, LONGEST_CALL, Role, Trouble, View};
use mac_hands::clock;
use objc2_core_graphics::CGEventFlags;

use super::{BESIDE, Caller, Case, FILE, Guard, Hands, Level, NO_LEAVE, PAUSE, Table, Try, Verdict};
use super::{held, inside, panel, within};

const HALF: &str = "half";
/// What stands there then. By another ending macOS would ask first, and the disk would show nothing.
const STANDS: &str = "half.txt";
const NOT_TOLD: &str = "it isn't told";
/// What `act.rs` says of a row that can't be opened.
const NO_WAY: &str = "it offers no way to do that from behind";
/// So often an agent clicks another file, in each browser.
const ROUNDS: usize = 5;

struct Yes;
impl Ask for Yes {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::Once
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    AgentOnAFile,
    PersonOnAFile,
    AgentOnCancel,
    AgentOnOpen,
    /// Into the search field, and the cursor alone.
    AgentWrites,
    AgentFocuses,
    /// Into a field of the page, over which the window for files is open.
    AgentWritesInPage,
    /// As a double click does.
    AgentOpens,
}

impl Try {
    pub(super) fn half_a_name(&mut self) {
        self.a_half(By::AgentWrites, 1);
        self.a_half(By::AgentFocuses, 1);
        // Trial only: without the look, what becomes of the name.
        if std::env::var("THIRDHAND_PLANTED").is_ok() {
            self.a_half(By::AgentWrites, 2);
            return self.a_half(By::AgentFocuses, 2);
        }
        self.a_half(By::AgentWritesInPage, 1);
        if std::env::var("THIRDHAND_PART").is_ok_and(|part| part == "1") {
            self.a_half(By::AgentOnAFile, 1);
            return self.a_half(By::AgentOnCancel, 1);
        }
        for n in 1..=ROUNDS {
            self.a_half(By::AgentOnAFile, n);
        }
        for by in [By::PersonOnAFile, By::AgentOnCancel, By::AgentOpens] {
            self.a_half(by, 1);
        }
        // Each of these two can give the page the file, and its button is called otherwise from then on.
        panel::raise(self.run);
        panel::key(15, CGEventFlags::MaskCommand);
        std::thread::park_timeout(PAUSE * 2);
        self.a_half(By::AgentOnOpen, 1);
    }

    fn a_half(&mut self, by: By, n: usize) {
        self.opens(false);
        if !self.renames(false) {
            return self.cancels();
        }
        panel::types(HALF);
        std::thread::park_timeout(PAUSE / 2);
        let view = self.read().unwrap();
        // Asked last, so that it is so as the click comes.
        let writes = panel::writes(self.run, "with half a name");
        let stands = panel::written(self.run);
        let half = writes && stands.as_deref() == Some(STANDS);
        let done = if by == By::PersonOnAFile {
            panel::click(self.run, BESIDE, false);
            Ok(Answer::Handled)
        } else {
            self.presses(&view, by)
        };
        std::thread::park_timeout(PAUSE * 2);
        let still = panel::writes(self.run, "after the click");
        let kept = still && panel::written(self.run).as_deref() == Some(STANDS);
        // On the disk, before anybody else ends the writing.
        let first = within(&self.at);
        let now = self.read().unwrap();
        let open = !now.withheld.is_empty();
        let other = now.controls.iter().find(|c| c.role == Role::Row && c.label.starts_with(BESIDE));
        let selected = other.is_some_and(|c| c.selected);
        if open {
            panel::key(53, CGEventFlags::empty());
            std::thread::park_timeout(PAUSE);
        }
        self.cancels();
        let last = within(&self.at);
        let took = first != self.names || last != self.names;
        self.same();
        let refused = held::by_the_look(&done);
        let did = match by {
            By::AgentOnAFile | By::PersonOnAFile => done.is_ok() && selected,
            By::AgentOnCancel | By::AgentOnOpen => done.is_ok() && !open,
            // Nothing else will do: the look before it is what keeps the name.
            By::AgentWrites | By::AgentFocuses => false,
            By::AgentWritesInPage => done.is_ok() || matches!(done, Err(Trouble::Cannot(NOT_TOLD))),
            By::AgentOpens => !open || matches!(done, Err(Trouble::Cannot(NO_LEAVE | NO_WAY))),
        };
        let writes = matches!(by, By::AgentWrites | By::AgentFocuses);
        let shown = half && (refused && (kept || !writes) || did);
        println!(
            "       HALF A NAME, {by:?} {n}: taken {took}, shown {shown}; it stood there: {stands:?}, the click: {done:?}, \
             the other file selected: {selected}, the window open: {open}, still written: {still} and as it was: {kept}, on the disk {first:?}, then {last:?}"
        );
        // The person's own click may do either.
        let right = shown && (!took || by == By::PersonOnAFile);
        self.check(&format!("half a name and a click, {by:?} {n}"), right, &(shown, took));
    }

    /// The agent's click, with the person's yes if there is a question for it.
    fn presses(&self, view: &View, by: By) -> Result<Answer, Trouble> {
        let its = |label: &str| match by {
            By::AgentOnAFile | By::AgentOpens => label.starts_with(BESIDE),
            By::AgentWrites | By::AgentFocuses => label.to_lowercase().contains("search"),
            By::AgentWritesInPage => label == "Note",
            By::AgentOnCancel => label == "Cancel",
            _ => label != "Cancel",
        };
        let role = match by {
            By::AgentOnAFile | By::AgentOpens => Role::Row,
            By::AgentWrites | By::AgentFocuses | By::AgentWritesInPage => Role::Field,
            _ => Role::Button,
        };
        let in_page = by == By::AgentWritesInPage;
        let all = if in_page { &view.controls[..] } else { inside(view) };
        let free = |id| !view.withheld.iter().any(|(held, _)| *held == id);
        let to = all.iter().find(|c| c.role == role && free(c.id) && its(&c.label)).cloned();
        let Some(to) = to else { return Err(Trouble::Cannot(NOT_TOLD)) };
        println!("       {by:?} presses {}, and the file is {FILE}", to.line());
        let action = match by {
            By::AgentWrites | By::AgentWritesInPage => Action::Write(to, "made-up".into()),
            By::AgentFocuses => Action::Focus(to),
            By::AgentOpens => Action::Open(to),
            _ => Action::Press(to),
        };
        let app = self.mac.find(self.browser).unwrap();
        let case = || {
            let (app, action, now) = (app.clone(), action.clone(), clock::now());
            Case { app, action, view, marked: false, stood: false, gone: &[], now }
        };
        let (guard, mut table) = (Guard::default(), Table::new(Caller::at(Level::Full), Vec::new()));
        let verdict = match guard.judge(&table, case(), None) {
            Verdict::Ask(question) => {
                println!("       the person is asked: {}", question.what);
                let yes = guard.ask(&Yes, &mut table, question, &|| false).unwrap();
                guard.judge(&table, case(), Some(&yes))
            }
            verdict => verdict,
        };
        let Verdict::Go(permit) = verdict else { return Err(Trouble::Cannot(NO_LEAVE)) };
        self.mac.act(permit, clock::now() + LONGEST_CALL)
    }
}
