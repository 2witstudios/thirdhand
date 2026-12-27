//! From the system's controls to ours: which are worth telling, what sort they are and what they hold.

use std::collections::{HashMap, HashSet};

use hands::{Control, Role, Tick};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{BS_DEFPUSHBUTTON, ES_MULTILINE};

use crate::uia::Element;
use crate::{desk, pages};

/// More than any agent can use at once.
const MOST: usize = 4000;
/// Of a very long table, this many rows.
const ROWS: usize = 300;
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
struct Around {
    /// The label of the control this is inside, so that its own text isn't told twice.
    label: String,
    host: isize,
    row: bool,
    page: bool,
    popup: Option<Key>,
    list: Option<Key>,
    depth: u8,
}

/// What the rows of each table held when all of them were last read, in order.
pub(crate) type Tables = HashMap<Vec<i32>, Vec<(Vec<i32>, Vec<Node>)>>;

#[derive(Default)]
pub(crate) struct Walk {
    pub(crate) nodes: Vec<Node>,
    pub(crate) cut: bool,
    pub(crate) tables: Tables,
    /// Something out of view that isn't in a table: reading only what is in view would lose it.
    pub(crate) hidden: bool,
    /// The tables as they were, if only what is in view was asked for.
    held: Option<Tables>,
    visited: usize,
    seen: HashSet<Vec<i32>>,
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
    let around =
        Around { host: node.host, row: node.in_row, page: node.control.page, popup, ..Around::default() };
    let mut walk = Walk::default();
    walk.go(&now, &around);
    walk.nodes.into_iter().next().filter(|n| n.key == node.key)
}

fn sort(e: &Element) -> UIA_CONTROLTYPE_ID {
    UIA_CONTROLTYPE_ID(e.int(UIA_ControlTypePropertyId))
}

fn is_row(e: &Element) -> bool {
    [UIA_ListItemControlTypeId, UIA_DataItemControlTypeId, UIA_TreeItemControlTypeId].contains(&sort(e))
}

impl Walk {
    /// With the tables as they were, it takes from there the rows that are out of view.
    pub(crate) fn new(held: Option<Tables>) -> Walk {
        Walk { held, ..Walk::default() }
    }

    fn go(&mut self, e: &Element, around: &Around) {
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
        let Some(node) = node(e, (number, sort(e).0), &class, around) else { return };
        let (role, open) = (node.control.role, node.open);
        let shuts = node.control.secure || role.writes() || role == Role::Popup && !open;
        let shown = role.acts() || !node.control.label.is_empty() || !node.control.value.is_empty();
        let mut inside = Around {
            host: node.host,
            row: around.row || role == Role::Row,
            page: around.page || role == Role::Page,
            popup: if open { Some(node.key.clone()) } else { around.popup.clone() },
            list: if sort(e) == UIA_ListControlTypeId { Some(node.key.clone()) } else { around.list.clone() },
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
        let kids = self.kids(e, &inside);
        if !inside.row && kids.iter().any(is_row) {
            self.table(e.number_in_system(), kids, &inside);
        } else {
            kids.iter().for_each(|kid| self.go(kid, &inside));
        }
        if shown {
            self.name_by_words(at);
        }
    }

    /// A table's rows. Those out of view are taken as they were if only what is in view was asked for.
    fn table(&mut self, table: Vec<i32>, kids: Vec<Element>, inside: &Around) {
        let (rows, rest): (Vec<_>, Vec<_>) = kids.into_iter().partition(is_row);
        rest.iter().for_each(|kid| self.go(kid, inside));
        let mut here: Vec<(Vec<i32>, Option<Element>)> =
            rows.into_iter().map(|r| (r.number_in_system(), Some(r))).collect();
        let was = self.held.as_mut().and_then(|h| h.remove(&table)).unwrap_or_default();
        let place: HashMap<Vec<i32>, usize> =
            here.iter().enumerate().map(|(i, (n, _))| (n.clone(), i)).collect();
        let mut now = Vec::new();
        for (row, held) in was {
            let there = place.get(&row).and_then(|i| here[*i].1.take());
            now.push(match there {
                Some(e) => (row, self.row(&e, inside)),
                None => {
                    self.nodes.extend(held.iter().cloned());
                    (row, held)
                }
            });
        }
        for (row, e) in here {
            if let Some(e) = e {
                now.push((row, self.row(&e, inside)));
            }
        }
        self.tables.insert(table, now);
    }

    fn row(&mut self, e: &Element, inside: &Around) -> Vec<Node> {
        let from = self.nodes.len();
        self.go(e, inside);
        self.nodes[from..].to_vec()
    }

    /// What is inside. All rows of a table, not only those in view, but of a very long one a part.
    fn kids(&mut self, e: &Element, inside: &Around) -> Vec<Element> {
        let kids = e.kids();
        if kids.len() <= ROWS {
            return kids;
        }
        let (rows, mut rest): (Vec<_>, Vec<_>) = kids.into_iter().partition(is_row);
        let first = rows.iter().position(|r| !r.yes(UIA_IsOffscreenPropertyId)).unwrap_or(0);
        if rows.len() > ROWS {
            self.cut = true;
            let to = (first + ROWS).min(rows.len());
            let value = format!("table of {} rows; these are {} to {to}", rows.len(), first + 1);
            let control = Control { role: Role::Text, value, depth: inside.depth, ..Control::default() };
            let key = (e.number_in_system(), -1);
            self.nodes.push(Node { key, ..bare(e, control, inside.host) });
        }
        rest.extend(rows.into_iter().skip(if rest.is_empty() { first } else { 0 }).take(ROWS));
        rest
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

fn bare(e: &Element, control: Control, host: isize) -> Node {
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

/// What a control is and holds. Nothing if it only repeats what is around it.
fn node(e: &Element, key: Key, class: &str, around: &Around) -> Option<Node> {
    let window = e.window();
    let secure = e.secure();
    let mut c = Control { secure, depth: around.depth, page: around.page, ..Control::default() };
    c.label = e.text(UIA_NamePropertyId);
    if !secure && e.yes(UIA_IsValuePatternAvailablePropertyId) {
        c.value = e.text(UIA_ValueValuePropertyId);
    }
    if around.page && c.value.ends_with('\n') && !e.kids().is_empty() {
        // A rich text box keeps a line break at its end that isn't part of its text.
        c.value.pop();
    }
    c.disabled = !e.yes(UIA_IsEnabledPropertyId);
    c.role = role(e, window, class, &c, around);
    match c.role {
        Role::Checkbox => {
            c.value.clear();
            c.tick = Some(match e.int(UIA_ToggleToggleStatePropertyId) {
                0 => Tick::Off,
                1 => Tick::On,
                _ => Tick::Mixed,
            });
        }
        Role::Radio => {
            c.value.clear();
            let on = e.yes(UIA_SelectionItemIsSelectedPropertyId);
            c.tick = Some(if on { Tick::On } else { Tick::Off });
        }
        Role::Slider => c.value = rounded(e),
        Role::Stepper if c.value.is_empty() => c.value = rounded(e),
        Role::Text if sort(e) == UIA_ProgressBarControlTypeId => c.value = rounded(e),
        Role::Text if c.value.is_empty() => c.value = std::mem::take(&mut c.label),
        Role::Area if c.value.is_empty() && !secure => c.value = document(e),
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
            let lines = lines || c.value.contains(['\n', '\r']) || around.page && pages::takes_lines(e);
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

fn document(e: &Element) -> String {
    let Some(text) = e.can::<IUIAutomationTextPattern>(UIA_TextPatternId) else { return String::new() };
    // SAFETY: ordinary calls.
    unsafe { text.DocumentRange().and_then(|all| all.GetText(100_000)) }
        .map(|t| t.to_string())
        .unwrap_or_default()
}

/// Whether it is the button Return presses, as far as a classic one says.
pub(crate) fn is_default(node: &Node) -> bool {
    // The last four bits say which sort of button it is.
    node.control.role == Role::Button
        && node.window != 0
        && desk::class(node.window) == "Button"
        && desk::style(node.window) & 0xF == BS_DEFPUSHBUTTON as u32
}
