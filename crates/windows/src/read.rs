//! From the system's controls to ours: which are worth telling, what sort they are and what they hold.

use std::collections::HashSet;

use engine::hands::Moment;
use engine::place::{Place, Site};
use engine::view::{Control, Role, Tick};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{BS_DEFPUSHBUTTON, ES_MULTILINE};

use crate::rows::{Lists, Tables, is_row};
use crate::uia::Element;
use crate::{desk, pages};

/// More than any agent can use at once.
const MOST: usize = 4000;
const DEEPEST: u8 = 60;

/// A control for as long as it lives: the system's number, and its sort, since some numbers are used twice.
pub(crate) type Key = (Vec<i32>, i32);

/// A control as it was read, with what is needed to use it.
#[derive(Clone)]
pub(crate) struct Node {
    pub(crate) element: Element,
    pub(crate) key: Key,
    pub(crate) control: Control,
    /// Its own window, or 0.
    pub(crate) window: isize,
    /// The window it is drawn in: its own or the nearest around it.
    pub(crate) host: isize,
    pub(crate) focused: bool,
    /// Whether it is in a row of a table.
    pub(crate) in_row: bool,
    /// The options of this pop-up are showing.
    pub(crate) open: bool,
    /// The pop-up it is an option of.
    pub(crate) of: Option<Key>,
    /// The list it is in.
    pub(crate) list: Option<Key>,
}

#[derive(Clone, Default)]
pub(crate) struct Around {
    /// The label of the control this is inside, so that its own text isn't told twice.
    pub(crate) label: String,
    pub(crate) host: isize,
    pub(crate) row: bool,
    /// The app's own window, or the page this is in.
    pub(crate) place: Place,
    /// That page's address, which a link's is compared with. Nobody else is told it.
    pub(crate) page: String,
    pub(crate) popup: Option<Key>,
    pub(crate) list: Option<Key>,
    /// In a menu bar.
    pub(crate) bar: bool,
    pub(crate) depth: u8,
}

#[derive(Default)]
pub(crate) struct Walk {
    pub(crate) nodes: Vec<Node>,
    pub(crate) cut: bool,
    pub(crate) tables: Tables,
    /// Something out of view that isn't in a table: reading only what is in view would lose it.
    pub(crate) hidden: bool,
    /// The tables as they were, if only what is in view was asked for.
    pub(crate) held: Option<Tables>,
    /// What was last acted on.
    pub(crate) used: Option<Key>,
    /// The rows of lists that keep some back, from the last read and from this one.
    pub(crate) lists: Lists,
    pub(crate) named: Lists,
    pub(crate) until: Moment,
    /// The browser's page, and whether it or another one says that it is still loading.
    pub(crate) page: Option<Key>,
    pub(crate) busy: bool,
    pub(crate) full: Vec<isize>,
    /// The windows that said nothing beside a message box.
    pub(crate) silent: Vec<isize>,
    visited: usize,
    pub(crate) seen: HashSet<Vec<i32>>,
}

const SKIPPED: [UIA_CONTROLTYPE_ID; 5] = [
    UIA_ScrollBarControlTypeId,
    UIA_TitleBarControlTypeId,
    UIA_ThumbControlTypeId,
    UIA_SeparatorControlTypeId,
    UIA_ToolTipControlTypeId,
];

/// The controls in a window or in anything else.
pub(crate) fn everything(walk: &mut Walk, root: &Element) {
    walk.go(root, &Around::default());
}

/// The same control as it is now.
pub(crate) fn again(node: &Node) -> Option<Node> {
    let now = node.element.again().ok()?;
    let popup = node.of.clone();
    let place = match &node.control.place {
        // A page is on itself. What it is in is around it.
        Place::Page(page) if node.control.role == Role::Page => {
            page.within.clone().map_or(Place::App, Place::Page)
        }
        place => place.clone(),
    };
    let around = Around { host: node.host, row: node.in_row, place, popup, ..Around::default() };
    let mut walk = Walk::default();
    walk.go(&now, &around);
    walk.nodes.into_iter().next().filter(|n| n.key == node.key)
}

pub(crate) fn sort(e: &Element) -> UIA_CONTROLTYPE_ID {
    UIA_CONTROLTYPE_ID(e.int(UIA_ControlTypePropertyId))
}

impl Walk {
    /// With the tables as they were, it takes from there the rows that are out of view.
    pub(crate) fn new(held: Option<Tables>, used: Option<Key>, lists: Lists, until: Moment) -> Walk {
        Walk { held, used, lists, until, ..Walk::default() }
    }

    pub(crate) fn go(&mut self, e: &Element, around: &Around) {
        if self.visited >= MOST || around.depth > DEEPEST {
            self.cut = true;
            return;
        }
        self.visited += 1;
        let class = e.text(UIA_ClassNamePropertyId);
        // The second: a Store app's buttons to minimise and close.
        if SKIPPED.contains(&sort(e)) || class == "ApplicationFrameTitleBarWindow" {
            return;
        }
        let number = e.number_in_system();
        // A dialog is found both by itself and inside the window it belongs to.
        if !self.seen.insert(number.clone()) {
            return;
        }
        let Some(mut node) = node(e, (number, sort(e).0), &class, around) else { return };
        let (role, open) = (node.control.role, node.open);
        let framed = around.place.is_page();
        let mut page = around.page.clone();
        if role == Role::Page {
            // The site is told. The rest of the address can hold a password.
            let address = std::mem::take(&mut node.control.value);
            if framed && pages::wraps(e, &address) {
                e.kids().iter().for_each(|kid| self.go(kid, around));
                return;
            }
            node.control.place = Place::page(&address, Some(&around.place));
            page = address;
        }
        if role == Role::Page && !framed {
            self.busy |= pages::busy(e);
            self.page.get_or_insert_with(|| node.key.clone());
        }
        let shuts = node.control.secure || role.writes() || role == Role::Popup && !open;
        let shown = role.acts()
            || role == Role::Page
            || !node.control.label.is_empty()
            || !node.control.value.is_empty();
        let mut inside = Around {
            host: node.host,
            row: around.row || role == Role::Row,
            place: node.control.place.clone(),
            page,
            popup: if open { Some(node.key.clone()) } else { around.popup.clone() },
            list: if sort(e) == UIA_ListControlTypeId { Some(node.key.clone()) } else { around.list.clone() },
            bar: sort(e) == UIA_MenuBarControlTypeId,
            depth: around.depth + u8::from(shown),
            label: around.label.clone(),
        };
        if role.acts() && !node.control.label.is_empty() {
            inside.label.clone_from(&node.control.label);
        }
        let at = self.nodes.len();
        if shown {
            self.hidden |= !inside.row && e.yes(UIA_IsOffscreenPropertyId);
            self.nodes.push(node);
        }
        if shuts {
            return;
        }
        // A list slides open, its end first, and an option is out of view until it has. All of them count.
        let all = if open && self.held.is_some() { e.again().ok() } else { None };
        let kids = self.kids(all.as_ref().unwrap_or(e), &inside);
        if !inside.row && kids.iter().any(is_row) {
            self.table(e.number_in_system(), kids, &inside);
        } else {
            kids.iter().for_each(|kid| self.go(kid, &inside));
        }
        if shown {
            self.name_by_words(at);
        }
    }

    /// A row or button without a name of its own is called by the words in it.
    fn name_by_words(&mut self, at: usize) {
        let control = &self.nodes[at].control;
        let (label, row) = (control.label.clone(), control.role == Role::Row);
        if !control.role.acts() || !control.value.is_empty() || !(label.is_empty() || row) {
            return;
        }
        let words: Vec<&str> =
            self.nodes[at + 1..].iter().map(|n| n.control.words()).filter(|w| !w.is_empty()).collect();
        // Some tables call a row by its first cell.
        if words.is_empty() || !label.is_empty() && (words.len() < 2 || words[0] != label) {
            return;
        }
        let all = words.len() <= 8;
        let label = words.into_iter().take(8).collect::<Vec<_>>().join(" · ");
        self.nodes[at].control.label = label;
        if all {
            // Said once is enough.
            let mut n = 0;
            self.nodes.retain(|node| {
                n += 1;
                n - 1 <= at || node.control.role != Role::Text
            });
        }
    }
}

pub(crate) fn bare(e: &Element, control: Control, host: isize) -> Node {
    Node {
        element: e.clone(),
        key: (Vec::new(), 0),
        control,
        window: 0,
        host,
        focused: false,
        in_row: false,
        open: false,
        of: None,
        list: None,
    }
}

/// Whether it is on. One that doesn't say is told as neither: the engine counts that like one that is on.
pub(crate) fn tick(e: &Element, radio: bool) -> Tick {
    e.tick(radio).unwrap_or(Tick::Mixed)
}

/// What a control is and holds. Nothing if it only repeats what is around it.
fn node(e: &Element, key: Key, class: &str, around: &Around) -> Option<Node> {
    let window = e.window();
    let secure = e.secure();
    let mut c = Control { secure, depth: around.depth, place: around.place.clone(), ..Control::default() };
    c.label = e.text(UIA_NamePropertyId);
    let valued = e.yes(UIA_IsValuePatternAvailablePropertyId);
    if !secure && valued {
        c.value = e.text(UIA_ValueValuePropertyId);
    }
    if around.place.is_page() && c.value.ends_with('\n') && (c.value == "\n" || !e.kids().is_empty()) {
        // A rich text box keeps a line break at its end that isn't part of its text. An emptied
        // one holds only that.
        c.value.pop();
    }
    // One that isn't made yet can't say. It is asked again once it is.
    c.disabled = !e.yes(UIA_IsEnabledPropertyId) && !e.unmade();
    c.role = role(e, window, class, &c, around);
    match c.role {
        Role::Checkbox | Role::Radio => {
            c.value.clear();
            c.tick = Some(tick(e, c.role == Role::Radio));
        }
        Role::Link => c.leads = Site::linked(&c.value, &around.page),
        Role::Slider => c.value = rounded(e),
        Role::Stepper if c.value.is_empty() => c.value = rounded(e),
        Role::Popup if c.value.is_empty() && !secure => c.value = chosen(e),
        Role::Combo if c.value.is_empty() && !secure && window != 0 => c.value = written(e),
        Role::Text if sort(e) == UIA_ProgressBarControlTypeId => c.value = rounded(e),
        Role::Text if c.value.is_empty() => c.value = std::mem::take(&mut c.label),
        // One that says itself that it holds nothing is believed.
        Role::Area if c.value.is_empty() && !secure && !(around.place.is_page() && valued) => {
            c.value = e.document()
        }
        _ => {}
    }
    if c.label.is_empty() && c.role != Role::Text {
        c.label = e.text(UIA_HelpTextPropertyId);
    }
    if c.role == Role::Tab
        && let Some(at) = c.label.find(" - Memory usage - ")
    {
        // Chrome adds how much memory a tab uses, which changes all the time.
        c.label.truncate(at);
    }
    if class == "MenuItemView"
        && let Some((name, keys)) = c.label.rsplit_once(' ')
        && (keys.contains('+') || keys.starts_with('F'))
        && engine::chord::Chord::parse(&keys.to_lowercase()).is_ok()
    {
        // Chromium's own menus add an item's keys to its name.
        c.label.truncate(name.len());
    }
    let repeats = !around.label.is_empty() && !around.row && around.label.contains(&c.value);
    if sort(e) == UIA_TextControlTypeId && repeats {
        return None;
    }
    let pressed = c.role == Role::Button && e.int(UIA_ToggleToggleStatePropertyId) == 1;
    c.selected = pressed || c.role != Role::Radio && e.yes(UIA_SelectionItemIsSelectedPropertyId);
    let expands = e.yes(UIA_IsExpandCollapsePatternAvailablePropertyId);
    let open = c.role.unfolds() && expands && e.int(UIA_ExpandCollapseExpandCollapseStatePropertyId) == 1;
    Some(Node {
        key,
        window,
        host: if window == 0 { around.host } else { window },
        focused: e.yes(UIA_HasKeyboardFocusPropertyId),
        in_row: around.row,
        open,
        of: around.popup.clone().filter(|_| c.role == Role::Option),
        list: around.list.clone(),
        ..bare(e, c, 0)
    })
}

#[allow(non_upper_case_globals)]
fn role(e: &Element, window: isize, class: &str, c: &Control, around: &Around) -> Role {
    let has = |p| e.yes(p);
    let invokes = has(UIA_IsInvokePatternAvailablePropertyId);
    let holds = has(UIA_IsValuePatternAvailablePropertyId);
    let writable = holds && !has(UIA_ValueIsReadOnlyPropertyId);
    match sort(e) {
        // Electron's own menu bar has buttons for its menus.
        UIA_ButtonControlTypeId if around.bar => Role::MenuItem,
        UIA_ButtonControlTypeId => Role::Button,
        UIA_SplitButtonControlTypeId => Role::MenuButton,
        UIA_CheckBoxControlTypeId => Role::Checkbox,
        UIA_RadioButtonControlTypeId => Role::Radio,
        // Classic pop-ups say they can be written in, so go by whether there is a field inside.
        UIA_ComboBoxControlTypeId => {
            let field = || e.kids().iter().any(|k| sort(k) == UIA_EditControlTypeId);
            let folds = has(UIA_IsExpandCollapsePatternAvailablePropertyId);
            if writable && (!folds || field()) { Role::Combo } else { Role::Popup }
        }
        // A cell.
        UIA_EditControlTypeId if around.row && !writable => Role::Text,
        UIA_EditControlTypeId => {
            let lines = class.eq_ignore_ascii_case("edit") && desk::style(window) & ES_MULTILINE as u32 != 0;
            let lines =
                lines || c.value.contains(['\n', '\r']) || around.place.is_page() && pages::takes_lines(e);
            if lines { Role::Area } else { Role::Field }
        }
        UIA_DocumentControlTypeId if writable || !holds && has(UIA_IsTextPatternAvailablePropertyId) => {
            Role::Area
        }
        UIA_DocumentControlTypeId => Role::Page,
        UIA_HyperlinkControlTypeId => Role::Link,
        UIA_ListItemControlTypeId if around.popup.is_some() => Role::Option,
        UIA_ListItemControlTypeId | UIA_TreeItemControlTypeId | UIA_DataItemControlTypeId => Role::Row,
        UIA_TabItemControlTypeId => Role::Tab,
        UIA_MenuItemControlTypeId => Role::MenuItem,
        UIA_SliderControlTypeId => Role::Slider,
        UIA_SpinnerControlTypeId => Role::Stepper,
        UIA_ProgressBarControlTypeId | UIA_TextControlTypeId => Role::Text,
        UIA_ImageControlTypeId if invokes => Role::Image,
        UIA_WindowControlTypeId if class == "#32770" || has(UIA_WindowIsModalPropertyId) => Role::Dialog,
        UIA_WindowControlTypeId => Role::Window,
        UIA_MenuControlTypeId | UIA_MenuBarControlTypeId => Role::Group,
        _ if invokes || has(UIA_IsTogglePatternAvailablePropertyId) => Role::Button,
        _ => Role::Group,
    }
}

fn rounded(e: &Element) -> String {
    ((e.number(UIA_RangeValueValuePropertyId) * 100.0).round() / 100.0).to_string()
}

/// What the field inside a box holds. The one in Windows' file window says itself that it is empty.
fn written(e: &Element) -> String {
    let field = |k: &Element| sort(k) == UIA_EditControlTypeId && !k.secure();
    e.kids().into_iter().find(field).map(|f| f.text(UIA_ValueValuePropertyId)).unwrap_or_default()
}

/// What a pop-up without a value of its own has selected.
fn chosen(e: &Element) -> String {
    let Some(p) = e.can::<IUIAutomationSelectionPattern>(UIA_SelectionPatternId) else {
        return String::new();
    };
    // SAFETY: ordinary calls.
    unsafe { p.GetCurrentSelection().and_then(|s| s.GetElement(0)).and_then(|one| one.CurrentName()) }
        .map(|name| name.to_string())
        .unwrap_or_default()
}

/// Whether a button says itself that Return presses it. Asks the app.
pub(crate) fn says_default(node: &Node) -> bool {
    let old = node.element.can::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId);
    // SAFETY: an ordinary call. The bit is the system's for a default button.
    old.and_then(|o| unsafe { o.CurrentState() }.ok()).is_some_and(|s| s & 0x100 != 0)
}

/// Whether it is the button Return presses, as far as a classic one says.
pub(crate) fn is_default(node: &Node) -> bool {
    // The last four bits say which sort of button it is.
    node.control.role == Role::Button
        && node.window != 0
        && desk::class(node.window) == "Button"
        && desk::style(node.window) & 0xF == BS_DEFPUSHBUTTON as u32
}
