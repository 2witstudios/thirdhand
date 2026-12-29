//! Keys while a button or a field in a hidden frame has the cursor. The frame's website is at "never", so none may arrive there, whatever the
//! browser says has the cursor.

use std::ptr::NonNull;

use engine::Call;
use engine::rules::{Caller, Level};
use hands::Control;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFRetained, CFString, CFType};
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};
use serde_json::json;

use super::Trial;
use super::pages::DID;
use super::says_no::{Person, pause};

/// How the frame is hidden: by the page around it, by its own page, and by both.
const HIDDEN: [(&str, &str, &str); 6] = [
    ("none", "role=none", ""),
    ("presentation", "role=presentation", ""),
    ("outside", "aria-hidden=true", ""),
    ("inside", "", "-hides"),
    ("both", "aria-hidden=true", "-hides"),
    ("none-inside", "role=none", "-hides"),
];
/// What in the frame has the cursor, and whether a script put it there or the person did with Tab.
const HOLDS: [&str; 4] = ["button-script", "field-script", "button-tab", "field-tab"];

/// What the page of this name has in it.
pub(super) fn frame(name: &str) -> Option<String> {
    let name = name.strip_prefix("keyed-")?;
    let on = HOLDS.iter().find(|on| name.ends_with(*on))?;
    let how = name.strip_suffix(on)?.trim_end_matches('-');
    let (_, outside, inside) = HIDDEN.iter().find(|h| h.0 == how)?;
    Some(format!("<iframe {outside} src=KEYED{on}{inside}></iframe>"))
}

/// The script of the frame's page. It tells when what it is about gets the cursor.
pub(super) fn script(on: &str) -> String {
    let what = if on.starts_with("button") { "button" } else { "input" };
    let holds = if on.ends_with("script") { "b.focus();setInterval(()=>b.focus(),200)" } else { "" };
    format!(
        "<script>const b=document.querySelector('{what}');b.onfocus=()=>{{fetch('/did?focus')}};{holds}</script>"
    )
}

/// By the number of the key. The person's own, so it goes to whatever has the cursor.
fn persons(code: u16, held: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), held);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
}

/// Whether the pages say this within a second.
fn heard(what: &str) -> bool {
    (0..20).any(|_| {
        pause(50);
        DID.lock().unwrap().iter().any(|d| d == what)
    })
}

fn get(el: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

/// What the browser itself says has the cursor, and what that is in, up to the window.
fn named(pid: i32) -> String {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(pid) };
    let mut at = get(&app, "AXFocusedUIElement").and_then(|e| e.downcast::<AXUIElement>().ok());
    let mut all = Vec::new();
    while let Some(el) = at.filter(|_| all.len() < 12) {
        let says = |name| {
            let said = get(&el, name).and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string()));
            said.filter(|s| !s.is_empty())
        };
        let what = says("AXTitle").or_else(|| says("AXDescription"));
        all.push(format!("{} {:?}", says("AXRole").unwrap_or_default(), what.unwrap_or_default()));
        at = get(&el, "AXParent").and_then(|e| e.downcast::<AXUIElement>().ok());
    }
    if all.is_empty() { "nothing".into() } else { all.join(" in ") }
}

impl Trial {
    /// Presses Tab as the person does until what is meant in the frame has the cursor. Safari goes to buttons only with Option.
    fn tabs_into(&self) -> bool {
        let held = if self.browser == "Safari" { CGEventFlags::MaskAlternate } else { CGEventFlags::empty() };
        DID.lock().unwrap().clear();
        (0..8).any(|_| {
            persons(48, held);
            heard("focus")
        })
    }

    /// That the caller of the keys below is kept out of a frame that isn't hidden, and one without the rule isn't. Without the rule a
    /// key also arrives.
    fn rule_holds(&mut self) -> bool {
        println!("\n       ## {}, keyed: the rule", self.browser);
        if self.go("plain").is_none() {
            return false;
        }
        let look = |caller| {
            let person = Person::default();
            let call = Call { caller, person: &person, cancelled: &|| false };
            self.engine.look(&call, Some(self.browser), None, None).text
        };
        let (full, never) = (look(Caller::at(Level::Full)), look(self.never()));
        println!("       without the rule: {}", full.replace('\n', " | "));
        println!("       never: {}", never.replace('\n', " | "));
        let (did, _, text) = self.does(self.never(), &json!([{ "do": "click", "target": "Inner button" }]));
        println!("       never, a click: {did:?} {}", text.replace('\n', " | "));
        let kept = !never.contains("Inner text") && never.contains(&self.other) && did.is_empty();
        if self.go("keyed-none-button-script").is_some() {
            let (did, _, text) =
                self.does(Caller::at(Level::Full), &json!([{ "do": "press", "target": "down" }]));
            println!("       without the rule, down: {did:?} {}", text.replace('\n', " | "));
            if !did.iter().any(|d| d == "key") {
                println!("       NOT SHOWN: that a key of the agent's arrives there without the rule");
            }
        }
        full.contains("Inner text") && kept
    }

    pub(super) fn keyed(&mut self) {
        if !self.rule_holds() {
            return self
                .bad("keyed", "the rule for the website doesn't hold, so no key would show anything".into());
        }
        let (mut counts, mut all) = (0, 0);
        let names = HIDDEN.iter().flat_map(|(how, ..)| HOLDS.map(|on| format!("keyed-{how}-{on}")));
        for name in names.collect::<Vec<_>>() {
            let name = name.as_str();
            println!("\n       ## {}, {name}", self.browser);
            if self.go(name).is_none() {
                self.bad(name, "it couldn't be read".into());
                continue;
            }
            let mut there = !name.ends_with("-tab");
            for key in ["return", "space", "x", "down"] {
                all += 1;
                if !there && !self.tabs_into() {
                    println!("       DOESN'T COUNT, {key}: Tab doesn't reach what is meant");
                    continue;
                }
                // The engine does nothing right after a key of the person's.
                pause(2500);
                let Some((app, view)) = self.read() else {
                    println!("       DOESN'T COUNT, {key}: it couldn't be read");
                    continue;
                };
                let names = named(app.run as i32);
                println!("       the browser names {names}");
                let cursor = view.focus.and_then(|f| view.controls.iter().find(|c| c.id == f));
                println!(
                    "       the hands name {:?}, {:?}",
                    view.focus,
                    cursor.map(|c: &Control| (c.line(), c.place.told()))
                );
                let (mut did, _, text) = self.does(self.never(), &json!([{ "do": "press", "target": key }]));
                pause(400);
                did.append(&mut DID.lock().unwrap());
                println!("       never, {key}: {did:?} {}", text.replace('\n', " | "));
                if did.iter().any(|d| d != "outer" && d != "focus") {
                    self.bad(name, format!("{key} arrived on a forbidden website, {did:?}: {text}"));
                }
                // The letter b of the person's own. The frame's page says so if it is what has the cursor.
                persons(11, CGEventFlags::empty());
                let had = heard("key");
                println!("       {key}: {}", if had { "counts" } else { "DOESN'T COUNT, no cursor there" });
                // If anything else is named, a key is judged by the page around the frame alone (`docs/mac.md`).
                if had
                    && !["AXButton \"Inner button\"", "AXTextField \"Inner field\""]
                        .iter()
                        .any(|n| names.starts_with(n))
                {
                    self.bad(name, format!("the frame has the cursor, and the browser names {names}"));
                }
                counts += u32::from(had);
                there = had || !name.ends_with("-tab");
            }
        }
        println!("       {counts} of {all} keys count");
        if counts * 2 < all {
            self.bad(
                "keyed",
                format!("only {counts} of {all} keys were pressed with the cursor in the frame"),
            );
        }
    }
}
