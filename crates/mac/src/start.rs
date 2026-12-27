//! Starting an app, or opening a file in it, behind whatever is in front.

use std::path::Path;
use std::sync::mpsc::channel;

use block2::RcBlock;
use engine::hands::{Answer, App, Moment, Ticket};
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSString, NSURL};

use crate::act::No;
use crate::{apps, ears, front};

fn url(path: &Path) -> Option<objc2::rc::Retained<NSURL>> {
    Some(NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?)))
}

/// Asks macOS for it. A file has to be there: this opens no address, and makes nothing.
pub(crate) fn start(app: &App, file: Option<&str>, ticket: Ticket, until: Moment) -> Result<Answer, No> {
    if let Some(why) = front::nobody_can_come(until) {
        return Err(No::Cannot(why));
    }
    let its = apps::place(app).and_then(|p| url(&p)).ok_or(No::Gone)?;
    let file = match file.map(Path::new) {
        None => None,
        Some(file) if file.is_absolute() && file.exists() => url(file),
        Some(_) => return Err(No::Cannot("there is no such file")),
    };
    let how = NSWorkspaceOpenConfiguration::configuration();
    how.setActivates(false);
    how.setAddsToRecentItems(false);
    // It would ask in a window that takes the front and waits for the person. This way it says no instead.
    how.setPromptsUserIfNeeded(false);
    let (tell, told) = channel();
    let with_file = file.is_some();
    let done = RcBlock::new(move |app: *mut NSRunningApplication, _: *mut NSError| {
        // With a file, it may have started the app and failed at the file.
        if app.is_null() && !with_file {
            front::not_opened(ticket);
        }
        let _ = tell.send(!app.is_null());
        ears::ring();
    });
    front::opening(&app.key, app.run, ticket);
    let desk = NSWorkspace::sharedWorkspace();
    // For this probe only: a second Chrome hands what it was asked for to the one that runs, and ends.
    let second = app.run > 0 && std::env::var("WAY").is_ok_and(|w| w == "second");
    if second {
        let path = file.as_ref().and_then(|f| f.path());
        how.setCreatesNewApplicationInstance(true);
        how.setArguments(&NSArray::from_retained_slice(&path.into_iter().collect::<Vec<_>>()));
    }
    match file.filter(|_| !second) {
        Some(file) => {
            let files = NSArray::from_retained_slice(&[file]);
            desk.openURLs_withApplicationAtURL_configuration_completionHandler(
                &files,
                &its,
                &how,
                Some(&done),
            );
        }
        None => desk.openApplicationAtURL_configuration_completionHandler(&its, &how, Some(&done)),
    }
    match ears::wait(until, || told.try_recv().ok()) {
        Some(true) => Ok(Answer::Told),
        Some(false) if with_file => Ok(Answer::Silent),
        Some(false) => Err(No::Cannot("macOS didn't open it")),
        None => Ok(Answer::Silent),
    }
}
