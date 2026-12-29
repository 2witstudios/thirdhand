//! How something is told to an agent, from what it says of itself.

use engine::place::{Place, Site};
use engine::view::{Control, Id, Role, Tick};

use super::{Facts, Spot};

/// What there was no time for, in words.
pub(super) fn slow(old: usize, missing: usize) -> String {
    let some = |n, what| match n {
        0 => None,
        1 => Some(format!("1 row out of view {what}")),
        n => Some(format!("{n} rows out of view {what}")),
    };
    let parts = [some(missing, "not shown"), some(old, "as last read")];
    format!("the app was too slow: {}", parts.into_iter().flatten().collect::<Vec<_>>().join(", "))
}

/// What something is to an agent. Its number comes later.
pub(super) fn control<E>(f: &Facts<E>, as_role: &str, place: &Place, at: &Spot) -> Control {
    let role = role(as_role, &f.subrole, at);
    // A field that can't say whether it holds a secret is taken to.
    let secure = f.subrole == "AXSecureTextField" || (f.unclear && role.writes());
    let ticked = || match f.value.as_str() {
        "1" => Tick::On,
        "0" => Tick::Off,
        _ => Tick::Mixed,
    };
    let tick = matches!(role, Role::Checkbox | Role::Switch | Role::Radio | Role::Disclosure).then(ticked);
    // A heading's value is its level, and a tab's says whether it is chosen.
    let holds = !secure && tick.is_none() && !matches!(role, Role::Heading | Role::Tab);
    let mut value = if holds { f.value.clone() } else { String::new() };
    let mut label = f.label.clone();
    if f.unread.name || f.unread.value && matches!(role, Role::Text | Role::Heading) {
        // Something else in its place would be taken for it.
        (label, value) = (String::new(), if role.acts() { value } else { String::new() });
    } else if label.is_empty() {
        // Named only by what they are.
        label = match f.subrole.as_str() {
            "AXCloseButton" => "close window",
            "AXIncrementArrow" => "increase",
            "AXDecrementArrow" => "decrease",
            _ => "",
        }
        .into();
    }
    // A page gives an option's words as its value.
    if place.is_page() && label.is_empty() && matches!(role, Role::Option | Role::MenuItem) {
        label = std::mem::take(&mut value);
    }
    let leads = || if f.unread.address { Some(Site::Untold) } else { Site::linked(&f.address, &at.page) };
    Control {
        id: Id(0),
        role,
        label,
        value,
        tick,
        selected: f.selected || (role == Role::Tab && f.value == "1"),
        disabled: f.disabled,
        secure,
        place: place.clone(),
        leads: (role == Role::Link).then(leads).flatten(),
        of: at.of.filter(|_| matches!(role, Role::Option | Role::MenuItem)),
        depth: at.told,
    }
    .without_memory()
}

fn role(role: &str, subrole: &str, at: &Spot) -> Role {
    match (role, subrole) {
        ("AXWindow", "AXDialog" | "AXSystemDialog") | ("AXSheet" | "AXPopover", _) => Role::Dialog,
        // A dialog in a page.
        (_, "AXApplicationDialog" | "AXApplicationAlertDialog") => Role::Dialog,
        ("AXWindow", _) => Role::Window,
        ("AXStaticText", _) => Role::Text,
        ("AXHeading", _) => Role::Heading,
        ("AXWebArea", _) => Role::Page,
        ("AXCheckBox", "AXSwitch") | ("AXSwitch", _) => Role::Switch,
        ("AXCheckBox", _) => Role::Checkbox,
        ("AXRadioButton", "AXTabButton") => Role::Tab,
        ("AXRadioButton", _) => Role::Radio,
        ("AXButton" | "AXColorWell", _) => Role::Button,
        ("AXLink", _) => Role::Link,
        ("AXRow", _) => Role::Row,
        ("AXPopUpButton", _) => Role::Popup,
        ("AXMenuButton", _) => Role::MenuButton,
        // An item of a menu that belongs to a control is one of its options.
        ("AXMenuItem", _) if at.of.is_some() => Role::Option,
        ("AXMenuItem", _) => Role::MenuItem,
        ("AXOption", _) => Role::Option,
        ("AXTextField", _) => Role::Field,
        ("AXTextArea", _) => Role::Area,
        ("AXComboBox", _) => Role::Combo,
        ("AXSlider", _) => Role::Slider,
        ("AXIncrementor", _) => Role::Stepper,
        ("AXDisclosureTriangle", _) => Role::Disclosure,
        ("AXImage", _) => Role::Image,
        _ => Role::Group,
    }
}
