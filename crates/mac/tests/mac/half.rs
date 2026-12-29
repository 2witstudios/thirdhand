//! What becomes of the name of a file that the person has half written when the agent clicks another file or one of the window's own two
//! buttons, writes into the search field or opens a file, and when the person clicks, to compare with. A round that doesn't show what it is about is red.

use std::process::Command;

use engine::guard::{Ask, Question, Said};
use hands::{Action, Answer, Control, LONGEST_CALL, Role, Trouble, View};
use mac_hands::clock;
use objc2_core_graphics::CGEventFlags;

use super::{BESIDE, Caller, Case, FILE, Guard, Hands, Level, NO_LEAVE, PAUSE, Table, Try, Verdict};
use super::{held, inside, no_leave, panel, within};

const HALF: &str = "half";
/// What stands there then. By another ending macOS would ask first, and the disk would show nothing.
const STANDS: &str = "half.txt";
const MADE_UP: &str = "made-up";
const NOT_TOLD: &str = "it isn't told";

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
        let writes = [By::AgentWrites, By::AgentFocuses, By::AgentWritesInPage];
        let clicks =
            [By::AgentOnAFile, By::PersonOnAFile, By::AgentOnCancel, By::AgentOnOpen, By::AgentOpens];
        writes.into_iter().chain(clicks).for_each(|by| self.a_half(by, false));
        // There a name needn't have a row around it.
        panel::shows("1");
        [By::AgentOnCancel, By::AgentWrites].into_iter().for_each(|by| self.a_half(by, true));
        self.behind(true);
        self.no_name(By::AgentOnCancel, true);
        panel::shows("2");
        self.behind(false);
        self.no_name(By::AgentOnCancel, false);
        self.no_name(By::AgentOnOpen, false);
        // The page has a file now, and its button is called otherwise.
        panel::raise(self.run);
        panel::key(15, CGEventFlags::MaskCommand);
        std::thread::park_timeout(PAUSE * 2);
    }

    fn a_half(&mut self, by: By, columns: bool) {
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
        let is = panel::in_columns(self.run);
        let half = writes && (is || !columns) && stands.as_deref() == Some(STANDS);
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
        let refused = matches!(done, Err(Trouble::Cannot(held::HALF)));
        let did = match by {
            By::PersonOnAFile => done.is_ok() && selected,
            By::AgentWritesInPage => {
                let holds = |c: &Control| c.in_page() && c.label == "Note" && c.value == MADE_UP;
                now.controls.iter().any(holds) || matches!(done, Err(Trouble::Cannot(NOT_TOLD)))
            }
            // The guard may keep these from the hands, as they give the page a file.
            By::AgentOpens | By::AgentOnOpen => {
                kept && (refused || matches!(done, Err(Trouble::Cannot(NO_LEAVE))))
            }
            // Nothing else will do: the look before it is what keeps the name.
            _ => refused && kept,
        };
        let shown = half && did;
        println!(
            "       HALF A NAME, {by:?}, in columns {is}: taken {took}, shown {shown}; it stood there: {stands:?}, the click: {done:?}, \
             the other file selected: {selected}, the window open: {open}, still written: {still} and as it was: {kept}, on the disk {first:?}, then {last:?}"
        );
        // The person's own click may do either.
        let right = shown && (!took || by == By::PersonOnAFile);
        self.check(&format!("half a name and a click, {by:?}, in columns {is}"), right, &(shown, took));
    }

    /// The person goes to another app with half a name, and the agent presses "Cancel" from behind it. There a browser tells no cursor (run
    /// 52548056056). Beside it a round in which the agent does nothing: what differs is ours.
    fn behind(&mut self, columns: bool) {
        let Some(alone) = self.goes_behind(columns, false) else { return };
        self.goes_behind(columns, true).filter(|with| *with != alone).inspect(|with| {
            let what = format!(
                "half a name from behind, in columns {columns}: the click changes what becomes of it"
            );
            self.check(&what, false, &(&alone, with));
        });
    }

    /// The names on the disk after the click, once the person is back, and in the end with the window gone. Nothing if the round doesn't count.
    fn goes_behind(&mut self, columns: bool, clicks: bool) -> Option<[Vec<String>; 3]> {
        let round = format!("half a name from behind, in columns {columns}, the agent clicks {clicks}");
        self.opens(false);
        if !self.renames(false) {
            self.cancels();
            return None;
        }
        panel::types(HALF);
        std::thread::park_timeout(PAUSE / 2);
        let is = panel::in_columns(self.run);
        let half = panel::writes(self.run, "with half a name")
            && panel::written(self.run).as_deref() == Some(STANDS);
        let (_, its) = panel::renaming(self.run);
        let _ = Command::new("open").args(["-a", "Finder"]).status();
        std::thread::park_timeout(PAUSE * 2);
        let front = panel::in_front();
        let ((stands, windows), before) = (panel::renaming(self.run), within(&self.at));
        let window =
            its.iter().any(|(kind, renames)| *renames && windows.iter().any(|(other, _)| other == kind));
        if stands.is_none() && window {
            println!("       THE FIELD ISN'T TOLD FROM BEHIND, but a window of the kind that had it is");
        }
        // The field says something else, or it is gone with its window: macOS has ended the writing.
        let ended = stands.as_ref().map_or(!window, |stands| stands != STANDS) || before != self.names;
        let done = clicks.then(|| self.read().and_then(|view| self.presses(&view, By::AgentOnCancel)));
        std::thread::park_timeout(PAUSE * 2);
        let ((still, _), after) = (panel::renaming(self.run), within(&self.at));
        let open = self.read().map(|v| !v.withheld.is_empty());
        // A name can be taken only as the app comes back.
        let _ = Command::new("open").args(["-a", self.browser]).status();
        std::thread::park_timeout(PAUSE * 2);
        let (back, came) = (within(&self.at), panel::in_front());
        self.cancels();
        std::thread::park_timeout(PAUSE);
        let last = within(&self.at);
        println!(
            "       HALF A NAME FROM BEHIND, in columns {is}, by `open`: in front {front}; the field said {stands:?}, its window there \
             {window}, the disk {before:?}; the click: {done:?}; then the field {still:?}, the window for files open {open:?}, the disk \
             {after:?}; back in {came} {back:?}; in the end {last:?}"
        );
        self.same();
        let shown = half && is == columns && front.contains("Finder") && came.contains(self.browser);
        if shown && ended {
            println!("       NOT TRIED, {round}: macOS ended it, and the disk had {before:?}");
            return None;
        }
        let right = match &done {
            None => true,
            Some(Ok(_)) => matches!(open, Ok(false)),
            // Refused, so the name has to be there still.
            Some(done) => held::by_the_look(done) && still == stands && after == before,
        };
        self.check(&round, shown && right, &(shown, &done));
        (shown && right).then_some([after, back, last])
    }

    /// The same buttons while a file is selected and no name is being written: both go. A browser that can't say where its cursor is would
    /// have an agent stuck in front of its window for files.
    fn no_name(&mut self, by: By, columns: bool) {
        self.opens(false);
        panel::writes(self.run, "before the click on the file");
        panel::click(self.run, FILE, false);
        let view = self.read().unwrap();
        // Nobody wrote anything. If this says a name, a file that is only selected counts as one.
        let writes = panel::writes(self.run, "with a file selected");
        let (selected, is) = (panel::selected(self.run, FILE), panel::in_columns(self.run));
        let done = self.presses(&view, by);
        std::thread::park_timeout(PAUSE * 2);
        let now = self.read().unwrap();
        let open = !now.withheld.is_empty();
        let has =
            now.controls.iter().any(|c| c.in_page() && (c.label.contains(FILE) || c.value.contains(FILE)));
        println!(
            "       NO NAME, {by:?}, in columns {is}, the file selected {selected}: {done:?}, the window open: {open}, \
             the page has the file: {has}, the cursor looks like a name: {writes}"
        );
        // Without the file's name the guard lets nobody open it, and nothing came to the hands.
        if by == By::AgentOnOpen && no_leave(&done) && view.file_windows.is_empty() {
            println!("       NOT TRIED: which file it is isn't told, so the guard said no");
        } else {
            let gave = has == (by == By::AgentOnOpen);
            let right = done.is_ok() && !open && gave && selected && (is || !columns);
            self.check(&format!("no name being written, {by:?}, in columns {is}"), right, &done);
        }
        self.cancels();
        self.same();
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
            By::AgentWrites | By::AgentWritesInPage => Action::Write(to, MADE_UP.into()),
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
