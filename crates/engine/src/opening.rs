//! Which apps there are, and opening one or a file in it.

use crate::engine::{CHANGED, Engine, Going, Outcome, words};
use crate::front::BUSY;
use crate::guard::{Case, Verdict};
use crate::hands::{Action, App, Kind, LONGEST_CALL, Scope};
use crate::place::Place;
use crate::rules::{Level, OFF};
use crate::table::Table;
use crate::text::{clip, harmless, one_line, shown};
use crate::view::View;
use crate::watch::{Doubts, Watch};

const FRONT: &str = "Opening it can bring it in front";
const HURRIED: &str = "It was opened in a short pause, since the person went on typing or clicking. If it came in front, a key or two of theirs may have gone to it.";
const STARTING: &str = "It was opened, and is still starting: it has no window yet. Look again in a moment.";

impl Engine {
    /// Every app there is, by name and key.
    pub(crate) fn apps(&self, call: &Going<'_>, table: &Table) -> Result<Outcome, String> {
        if let Some(why) = self.halted(call) {
            return Err(why.to_owned());
        }
        if table.caller().level() == Level::Off {
            return Err(OFF.to_owned());
        }
        let front = self.hands.person().front.app;
        let all = self.hands.apps();
        let mut lines: Vec<String> = Vec::new();
        for app in &all {
            let mut line = format!("{}\t{}", one_line(&app.name), one_line(&app.key));
            if all.iter().any(|a| a.run != app.run && a.name == app.name) {
                line += &format!("\tone of several: use {} as the app", app.run);
            }
            if matches!(app.kind, Kind::OffLimits | Kind::Unknown) {
                line += "\toff limits";
            }
            if front == Some(app.run) {
                line += "\tin front";
            }
            lines.push(harmless(&line));
        }
        lines.sort();
        Ok(Outcome { text: clip(&lines.join("\n"), 15_000), ..Outcome::default() })
    }

    /// The app a name means, if this agent may use it and the system lets us.
    pub(crate) fn admitted(&self, call: &Going<'_>, table: &mut Table, name: &str) -> Result<App, String> {
        loop {
            if let Some(why) = self.halted(call) {
                return Err(why.to_owned());
            }
            let app =
                self.hands.find(name).ok_or_else(|| format!("There is no app called {}.", shown(name)))?;
            self.enter(call, table, &app, &Place::App)?;
            let over = || self.halted(call).is_some();
            match call.person.allows(&app, table.caller().level(), &over) {
                // They may have stopped it meanwhile, which is said above.
                Err(why) if !over() => return Err(why),
                Ok(false) => return Ok(app),
                _ => {}
            }
        }
    }

    /// Starts an app, or opens a file in it, and waits for the window. `note` is what the agent has to know of how.
    pub(crate) fn open(
        &self,
        call: &Going<'_>,
        table: &mut Table,
        name: &str,
        (app, file): (App, Option<&str>),
        note: &mut Option<&'static str>,
    ) -> Result<App, String> {
        let halt = || self.halted(call);
        let doubts = Doubts::default();
        let nothing = View::default();
        let action = Action::Start(file.map(str::to_owned));
        let case = |app: &App| Case {
            app: app.clone(),
            action: action.clone(),
            view: &nothing,
            gone: &[],
            marked: false,
            stood: false,
            now: self.hands.now(),
        };
        let (mut now, mut yes) = (app.clone(), None);
        let permit = loop {
            match self.guard.judge(table, case(&now), yes.as_ref()) {
                Verdict::Go(permit) if permit.app().key == app.key => break permit,
                Verdict::Never(no) => return Err(table.refuse(0, no)),
                Verdict::Ask(question) if yes.as_ref().is_none_or(|y| !y.counts(table)) => {
                    let said = self.guard.ask(call.person, table, question, &|| halt().is_some());
                    // One that wasn't shown by then isn't to be asked again.
                    if let Some(why) = halt() {
                        return Err(why.to_owned());
                    }
                    // It may be another app by now, or gone.
                    (yes, now) = (said?, self.admitted(call, table, name)?);
                }
                _ => return Err(CHANGED.to_owned()),
            }
        };
        let app = permit.app().clone();
        let noted = table.noted();
        let mut watch = Watch::new(self, app, &halt, &doubts);
        if let Err(why) = watch.until_still(self.limits.still, FRONT) {
            // Whoever types for minutes loses a key or two, and has the front back. That is better than no work at all.
            if watch.unready(self.limits.gap).is_some_and(|why| why != BUSY) {
                return Err(words(why));
            }
            watch.until_still(self.limits.gap, FRONT).map_err(words)?;
            *note = Some(HURRIED);
        }
        table.note(0, permit.by(), true);
        watch.start(permit).inspect_err(|_| table.take_back(noted)).map_err(words)?;
        let end = watch.now() + self.limits.open;
        // Not every app says which file a window shows, so that is waited for and then done without.
        let shows = |view: &View| {
            file.is_none_or(|f| view.files.iter().any(|o| o.path == f)) || self.hands.now() >= end
        };
        loop {
            let mut why = STARTING.to_owned();
            if let Some(app) = self.hands.find(name).filter(|a| a.running) {
                self.enter(call, table, &app, &Place::App)?;
                watch.app = app;
                match watch.read_by(Scope::Visible, end.max(watch.now() + LONGEST_CALL)) {
                    Ok(view) if !view.controls.is_empty() && shows(&view) => return Ok(watch.app),
                    Ok(_) => {}
                    Err(no) => why = format!("It was opened. {}", words(no)),
                }
            }
            if watch.now() >= end {
                return Err(why);
            }
            watch.pause(end).map_err(|why| format!("It was opened, but not seen: {}", words(why)))?;
        }
    }
}
