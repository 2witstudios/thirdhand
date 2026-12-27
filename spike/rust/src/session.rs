//! `AX.walk` and `Session.read` of the Swift prototype, line for line, so both do the same work.
use crate::ax::{El, Names};
use std::collections::{HashMap, HashSet};

const ATTRIBUTES: [&str; 10] =
    ["AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXEnabled", "AXSelected", "AXPlaceholderValue", "AXHelp", "AXChildren"];

pub struct Element {
    pub role: String, pub subrole: String, pub title: String, pub description: String, pub value: String,
    pub enabled: bool, pub selected: bool,
    pub placeholder: String, pub help: String, pub children: Vec<El>,
}

#[derive(Clone)]
pub struct Node {
    pub el: El, pub role: String, pub label: String, pub value: String,
    enabled: bool, selected: bool, secure: bool, depth: usize,
}
impl Node {
    pub fn actionable(&self) -> bool { actionable(&self.role) }
}
fn actionable(role: &str) -> bool {
    matches!(role, "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXPopUpButton" | "AXMenuButton" | "AXTextField"
        | "AXTextArea" | "AXComboBox" | "AXSlider" | "AXLink" | "AXRow" | "AXMenuItem" | "AXDisclosureTriangle"
        | "AXIncrementor" | "AXImage" | "AXColorWell" | "AXSwitch" | "AXOption")
}

const LIMIT: usize = 4000;
struct Walk<'a> { names: &'a Names, held: HashMap<El, Vec<Node>>, visited: usize, out: Vec<Node> }

impl Walk<'_> {
    fn walk(&mut self, root: &El, under: &str, depth: usize, page: bool, parent: &str) {
        if self.visited >= LIMIT || depth >= 60 { return }
        self.visited += 1;
        let Some(e) = root.read(self.names) else { return };
        let mut role = e.role;
        let page = page || role == "AXWebArea";
        if page && role == "AXStaticText" && parent == "AXList" { role = "AXOption".into() }
        let secure = e.subrole == "AXSecureTextField";
        if matches!(e.subrole.as_str(), "AXMinimizeButton" | "AXZoomButton" | "AXFullScreenButton") { return }
        let mut value = if secure || role == "AXHeading" { String::new() } else { e.value };
        let mut label = if e.title.is_empty() { e.description } else { e.title };
        if label.is_empty() { label = e.placeholder }
        if label.is_empty() { label = e.help }
        if label.is_empty() {
            label = match e.subrole.as_str() { "AXCloseButton" => "close window", "AXIncrementArrow" => "increase", "AXDecrementArrow" => "decrease", _ => "" }.into();
        }
        if page && label.is_empty() && (role == "AXOption" || role == "AXMenuItem") { label = std::mem::take(&mut value) }
        let (mut kids, mut table) = (e.children, false);
        if role == "AXTable" || role == "AXOutline" {
            let (rows, seen) = (root.elements("AXRows"), root.elements("AXVisibleRows"));
            table = !rows.is_empty();
            // The prototype makes this set on every read and uses it only on light ones.
            std::hint::black_box(seen.iter().cloned().collect::<HashSet<El>>());
            if rows.len() <= 300 { if table { kids = rows } }
            else {
                let from = seen.first().and_then(|f| rows.iter().position(|r| r == f)).unwrap_or(0);
                let to = (from + 300).min(rows.len());
                let value = format!("table of {} rows; these are {} to {to}", rows.len(), from + 1);
                kids = rows[from..to].to_vec();
                self.out.push(Node { el: root.clone(), role: "AXStaticText".into(), label: String::new(), value, enabled: true, selected: false, secure: false, depth });
            }
        }
        if role == "AXMenu" && (!page || parent == "AXPopUpButton") { return }
        if role == "AXStaticText" && !under.is_empty() && under.contains(if value.is_empty() { &label } else { &value }.as_str()) { return }
        let (at, acts) = (self.out.len(), actionable(&role));
        let shown = acts || !label.is_empty() || (role == "AXStaticText" && !value.is_empty());
        if shown {
            self.out.push(Node { el: root.clone(), role: role.clone(), label: label.clone(), value: value.clone(), enabled: e.enabled, selected: e.selected, secure, depth });
        }
        if role == "AXMenuBar" || role == "AXScrollBar" { return }
        let below = if (acts || role == "AXHeading") && !label.is_empty() { &label } else { under };
        for k in &kids {
            let from = self.out.len();
            self.walk(k, below, if shown { depth + 1 } else { depth }, page, &role);
            if table { self.held.insert(k.clone(), self.out[from..].to_vec()); }
        }
        if shown && acts && label.is_empty() && value.is_empty() {
            let words: Vec<&str> = self.out[at + 1..].iter().map(|n| if n.label.is_empty() { &n.value } else { &n.label }.as_str()).filter(|w| !w.is_empty()).collect();
            let (count, name) = (words.len(), words[..words.len().min(8)].join(" · "));
            if count > 0 {
                self.out[at].label = name;
                if count <= 8 {
                    let mut i = 0;
                    self.out.retain(|n| { i += 1; i <= at + 1 || n.role != "AXStaticText" });
                }
            }
        }
    }
}

pub struct Session {
    pub app: El, names: Names,
    refs: HashMap<El, usize>, by_ref: HashMap<usize, Node>, next: usize,
    pub lines: Vec<String>, pub nodes: Vec<Node>,
}
impl Session {
    pub fn new(pid: i32) -> Session {
        Session { app: El::app(pid), names: Names::new(&ATTRIBUTES), refs: HashMap::new(), by_ref: HashMap::new(), next: 1, lines: Vec::new(), nodes: Vec::new() }
    }

    pub fn windows(&self) -> Vec<El> {
        let all = self.app.elements("AXWindows");
        let Some(focused) = self.app.element("AXFocusedWindow") else { return all };
        let rest: Vec<El> = all.into_iter().filter(|w| *w != focused).collect();
        std::iter::once(focused).chain(rest).collect()
    }

    pub fn read(&mut self) {
        let mut w = Walk { names: &self.names, held: HashMap::new(), visited: 0, out: Vec::new() };
        for window in self.windows() { w.walk(&window, "", 0, false, "") }
        let found = w.out;
        let (mut keep, mut by_ref, mut text) = (HashMap::new(), HashMap::new(), Vec::with_capacity(found.len()));
        for n in &found {
            let mut line = " ".repeat(n.depth.min(12));
            if n.actionable() {
                let r = self.refs.get(&n.el).copied().unwrap_or_else(|| { self.next += 1; self.next - 1 });
                keep.insert(n.el.clone(), r);
                by_ref.insert(r, n.clone());
                line += &format!("[e{r}] ");
            }
            line += &describe(n);
            text.push(line);
        }
        (self.refs, self.by_ref, self.nodes, self.lines) = (keep, by_ref, found, text);
    }

    pub fn find(&self, label: &str) -> &Node { self.nodes.iter().find(|n| n.actionable() && n.label == label).unwrap_or_else(|| panic!("no control {label}")) }
    pub fn known(&self) -> usize { self.by_ref.len() }
}

fn describe(n: &Node) -> String {
    let role = n.role.replace("AX", "").to_lowercase();
    let clip = |s: &str| {
        let one = s.replace('\n', "⏎");
        if one.chars().count() > 160 { one.chars().take(160).chain(['…']).collect() } else { one }
    };
    let mut s = if role == "statictext" { "text".into() } else { role };
    if !n.label.is_empty() { s += &format!(" \"{}\"", clip(&n.label)) }
    if n.secure { s += " (password)" }
    else if matches!(n.role.as_str(), "AXCheckBox" | "AXRadioButton" | "AXSwitch") { s += match n.value.as_str() { "1" => " on", "0" => " off", _ => " mixed" } }
    else if !n.value.is_empty() && n.value != n.label { s += &format!(" = \"{}\"", clip(&n.value)) }
    if !n.enabled { s += " disabled" }
    if n.selected { s += " selected" }
    s
}
