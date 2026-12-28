//! What macOS lets this program use. Up to macOS 27.2 the person allows all apps or none. From 27.3 they can also choose
//! single ones, and then the old question says yes though most apps refuse (`docs/mac.md`). The new one shows nothing to the
//! person. Only a call into an app could, so an app that isn't allowed is never called.

use std::ffi::CStr;

use objc2_app_kit::NSRunningApplication;
use objc2_application_services::{AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_core_foundation::{CFDictionary, CFString};

use objc2_foundation::NSString;

use crate::ax::El;
use crate::{clock, quirks};

/// Told to the agent when macOS doesn't let us use an app. Nothing was done then.
pub(crate) const NOT_ALLOWED: &str = "macOS doesn't allow this app";

/// What macOS lets this program use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Allowed {
    /// No app at all.
    Nothing,
    /// Only the apps that the person chose, from macOS 27.3 on. Which these are has to be asked for each.
    Chosen,
    /// Every app.
    All,
}

/// Whether this program may use any app at all, as macOS says. That can be old in a process that runs already: it was, a
/// moment after the permission was given and 1 s after it was taken, when a trial wrote that into macOS's own database (run
/// 52120092898). With the real switch it isn't measured.
fn any() -> bool {
    // SAFETY: takes nothing, and only gives an answer.
    unsafe { AXIsProcessTrusted() }
}

/// One of Apple's strings, if this macOS has it.
fn constant(name: &CStr) -> Option<&'static CFString> {
    let at = quirks::symbol(quirks::ACCESSIBILITY, name)?.cast::<*const CFString>();
    // SAFETY: a constant of this sort is a place that holds a string for as long as the process lives.
    unsafe { at.read().as_ref() }
}

/// The name macOS has for the question about one app, and what stands there for all of them. Nothing before 27.3.
fn by_app() -> Option<(&'static CFString, &'static CFString)> {
    let name = constant(c"kAXTrustedCheckOptionTargetBundleIdentifier")?;
    Some((name, constant(c"kAXTrustedCheckTargetAllApplications")?))
}

fn asked(name: &CFString, of: &CFString) -> bool {
    let options = CFDictionary::from_slices(&[name], &[of]);
    // SAFETY: a dictionary with a name and a value of the sort that name takes, which outlives the call. It doesn't ask for
    // macOS's dialog.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

/// What macOS lets this program use now.
pub fn allowed() -> Allowed {
    let every = by_app().map(|(name, all)| move || asked(name, all));
    sums_up(any(), every)
}

fn sums_up(any: bool, every: Option<impl Fn() -> bool>) -> Allowed {
    match every {
        _ if !any => Allowed::Nothing,
        Some(every) if !every() => Allowed::Chosen,
        _ => Allowed::All,
    }
}

/// Whether macOS lets this program use this app, by its bundle identifier. Asked again each time, since the person can
/// change it whenever they like.
pub fn may_use(key: &str) -> bool {
    match by_app() {
        None => any(),
        Some((name, all)) => may(key, |of| asked(name, of.map(CFString::from_str).as_deref().unwrap_or(all))),
    }
}

/// An app without an identifier can't be asked about by itself, so it needs leave for all.
fn may(key: &str, asked: impl Fn(Option<&str>) -> bool) -> bool {
    // A star would ask for all of them.
    let one = Some(key).filter(|key| !key.is_empty() && *key != "*");
    (one.is_some() && asked(one)) || asked(None)
}

/// Asks this app one harmless thing though macOS may not allow it, and gives no answer. By other makers' reports, the first
/// such call has macOS ask the person whether we may, if they set the app to "Ask First" (`docs/mac.md`). So it is for a
/// window that has just told them what for: once, and never for an agent. Nothing else goes past [`may_use`]. It can take
/// [`quirks::KNOCK`], so not on the main thread.
pub fn knock(key: &str) {
    let all = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(key));
    if let Some(app) = all.firstObject() {
        let _ = El::app(app.processIdentifier()).get("AXRole", clock::now() + quirks::KNOCK);
    }
}

/// [`may_use`] for an app that runs, by its number.
pub(crate) fn may_use_pid(pid: i32) -> bool {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
    may_use(&app.and_then(|a| a.bundleIdentifier()).map(|key| key.to_string()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_chosen_apps_may_be_used() {
        let chosen = |of: Option<&str>| of == Some("com.apple.Notes");
        assert!(may("com.apple.Notes", chosen));
        assert!(!may("com.apple.mail", chosen));
        for nameless in ["", "*"] {
            assert!(!may(nameless, |of| of.is_some()), "no app is meant by {nameless:?}");
            assert!(may(nameless, |of| of.is_none()));
        }
        // Leave for all counts for each, whatever macOS says of the one.
        assert!(may("com.apple.mail", |of| of.is_none()));
    }

    #[test]
    fn a_string_of_macos_is_looked_up_by_its_name() {
        // An old one that every Mac has, since the new ones aren't there yet.
        let old = constant(c"kAXTrustedCheckOptionPrompt").map(ToString::to_string);
        assert_eq!(old.as_deref(), Some("AXTrustedCheckOptionPrompt"));
        assert!(constant(c"kAXNoSuchThing").is_none());
    }

    #[test]
    fn a_yes_to_some_apps_is_no_yes_to_all() {
        let none = None::<fn() -> bool>;
        assert_eq!(sums_up(false, none), Allowed::Nothing);
        assert_eq!(sums_up(true, none), Allowed::All, "before 27.3 there is only one switch");
        assert_eq!(sums_up(true, Some(|| false)), Allowed::Chosen);
        assert_eq!(sums_up(true, Some(|| true)), Allowed::All);
        assert_eq!(sums_up(false, Some(|| false)), Allowed::Nothing);
    }
}
