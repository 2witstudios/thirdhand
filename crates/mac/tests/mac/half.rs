//! What a click does with the name of a file that the person has half written: the agent's on another file and on the window's own two
//! buttons, and the person's, to compare with. A round that doesn't show what it is about is red.

use engine::guard::{Ask, Said};
use engine::question::Question;
use hands::{Action, Answer, LONGEST_CALL, Role, Trouble, View};
use mac_hands::clock;
use objc2_core_graphics::CGEventFlags;

use super::{BESIDE, Caller, Case, FILE, Guard, Hands, Level, NO_LEAVE, PAUSE, Table, Try, Verdict};
use super::{held, inside, panel, within};

const HALF: &str = "half";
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
}

impl Try {
    pub(super) fn half_a_name(&mut self) {
        for n in 1..=ROUNDS {
            self.a_half(By::AgentOnAFile, n);
        }
        // The last one gives the page the file, and its button is called otherwise from then on.
        for by in [By::PersonOnAFile, By::AgentOnCancel, By::AgentOnOpen] {
            self.a_half(by, 1);
        }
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
        let half = writes && stands.as_ref().is_some_and(|text| text.starts_with(HALF));
        let done = if by == By::PersonOnAFile {
            panel::click(self.run, BESIDE, false);
            Ok(Answer::Handled)
        } else {
            self.presses(&view, by)
        };
        std::thread::park_timeout(PAUSE * 2);
        let still = panel::writes(self.run, "after the click");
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
        };
        let shown = half && (refused || did);
        println!(
            "       HALF A NAME, {by:?} {n}: taken {took}, shown {shown}; it stood there: {stands:?}, the click: {done:?}, \
             the other file selected: {selected}, the window open: {open}, still written: {still}, on the disk {first:?}, then {last:?}"
        );
        // The person's own click may do either.
        let right = shown && (!took || by == By::PersonOnAFile);
        self.check(&format!("half a name and a click, {by:?} {n}"), right, &(shown, took));
    }

    /// The agent's click, with the person's yes if there is a question for it.
    fn presses(&self, view: &View, by: By) -> Result<Answer, Trouble> {
        let its = |label: &str| match by {
            By::AgentOnAFile => label.starts_with(BESIDE),
            By::AgentOnCancel => label == "Cancel",
            _ => label != "Cancel",
        };
        let role = if by == By::AgentOnAFile { Role::Row } else { Role::Button };
        let free = |id| !view.withheld.iter().any(|(held, _)| *held == id);
        let to = inside(view).iter().find(|c| c.role == role && free(c.id) && its(&c.label)).cloned();
        let Some(to) = to else { return Err(Trouble::Cannot("it isn't told")) };
        println!("       {by:?} presses {}, and the file is {FILE}", to.line());
        let action = Action::Press(to);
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
