//! What is known of one running app: the numbers of its controls, and which lists were asked for.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use engine::hands::{Moment, Scope};
use engine::view::{Control, File, Id, Role, View};

use windows::Win32::UI::Accessibility::{UIA_NamePropertyId, UIA_PaneControlTypeId};

use crate::desk::Win;
use crate::read::{self, Key, Node, Walk};
use crate::rows::{Lists, Tables};
use windows::Win32::UI::Accessibility::UIA_ClassNamePropertyId;
use crate::{No, apps, classic, clock, desk, ears, order, pages, preview, quirks, uia};

/// Two reads in a row, with nothing done or heard between, are one read.
const FRESH: Duration = Duration::from_millis(30);
/// With more rows than this it is worth it to leave out those out of view.
const LONG: usize = 25;

struct Last {
    view: View,
    ended: Moment,
    /// How much the app had announced when it began.
    heard: u64,
    whole: bool,
}

/// The focus is on something that isn't told. No control has this number.
const ELSEWHERE: Id = Id(u64::MAX);

pub(crate) struct Session {
    pub(crate) pid: u32,
    files: Vec<PathBuf>,
    folders: bool,
    ids: HashMap<Key, Id>,
    pub(crate) nodes: HashMap<Id, Node>,
    /// Classic pop-ups whose options were asked for. They are read without opening the list, which
    /// would lie over the person's windows.
    pub(crate) unfolded: Vec<Id>,
    /// The pop-ups that were opened, and the rows that were there before each. The last one is the first.
    opened: Vec<(Key, HashSet<Key>)>,
    /// The windows that had something in them.
    full: Vec<isize>,
    /// The rows of long tables, if reading only what is in view loses nothing else.
    tables: Option<Tables>,
    lists: Lists,
    last: Option<Last>,
    /// The button Return presses, found out just before it would have.
    default: Option<Id>,
    /// What was last acted on.
    used: Option<Key>,
    /// The page that was waited for in vain, or that there was none. Some never finish loading.
    waited: Option<Option<Key>>,
}

/// Numbers are never used twice, so an old one can't mean another control.
fn fresh() -> Id {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Id(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Reads the windows on another thread and waits for it no longer than until then: an app can stop
/// answering halfway, and UI Automation then holds its caller for more than a second.
pub(crate) fn walk(
    windows: Vec<Win>,
    held: Option<Tables>,
    used: Option<Key>,
    lists: Lists,
    full: Vec<isize>,
    until: Moment,
) -> Result<Walk, No> {
    let (tell, done) = channel();
    std::thread::spawn(move || {
        let near = held.is_some();
        let mut walk = Walk::new(held, used, lists, until);
        let read = windows.iter().try_for_each(|w| {
            // None of a window that closed since they were listed.
            let Some(root) = root(w, near, full.contains(&w.handle), until)? else { return Ok(()) };
            walk.full.extend(says(&root).then_some(w.handle));
            let had = walk.nodes.len();
            read::everything(&mut walk, &root);
            let got = walk.nodes.len() - had;
            let mut line = format!("{:x} {} was full {} nodes {got} cut {}", w.handle, w.class, full.contains(&w.handle), walk.cut);
            if got < 2 && full.contains(&w.handle) && w.class.starts_with("Chrome") {
                fn tree(e: &uia::Element, deep: usize, into: &mut String) {
                    into.push_str(&format!(" ({} {:?} {:?}", read::sort(e).0, e.text(UIA_ClassNamePropertyId), e.number_in_system()));
                    if deep < 7 { e.kids().iter().for_each(|k| tree(k, deep + 1, into)); }
                    into.push(')');
                }
                tree(&root, 0, &mut line);
                line.push_str(" AGAIN AT ONCE");
                if let Ok(now) = uia::window(w.handle, near) { tree(&now, 0, &mut line); }
            }
            walk.tr.push(line);
            Ok(())
        });
        let _ = tell.send(read.map(|()| walk));
    });
    done.recv_timeout(clock::left(until)).unwrap_or(Err(No::Hung))
}

/// Whether there is anything in it but frames without a name.
fn says(e: &uia::Element) -> bool {
    let named =
        |k: &uia::Element| read::sort(k) != UIA_PaneControlTypeId || !k.text(UIA_NamePropertyId).is_empty();
    e.kids().iter().any(|k| named(k) || says(k))
}

/// Where reading a window begins. Nothing if it closed. One that was `full` and says nothing is asked again.
fn root(w: &Win, near: bool, full: bool, until: Moment) -> Result<Option<uia::Element>, No> {
    let (since, mut times) = (clock::now(), 0u32);
    let mut root = None;
    let most = quirks::CLOSING.min(clock::left(until));
    let empty = |near| uia::window(w.handle, near).is_ok_and(|root| !says(&root));
    let known = ears::until(w.pid, most, || {
        root = desk::answers(w.handle, until).then(|| uia::window(w.handle, near).ok()).flatten();
        let lost = |root: &uia::Element| full && !says(root) && empty(false);
        let again = root.as_ref().is_some_and(|root| lost(root)); times += u32::from(again);
        root.is_some() && !again || !desk::shown(w.handle)
    });
    if times > 0 { trace(format!("ASKED AGAIN {} {times} times, known {known}, shown {}, {:?}", w.class, desk::shown(w.handle), clock::now().since(since))); }
    if known || root.is_some() { Ok(root) } else { Err(No::Hung) }
}

/// The one list that wasn't there before the pop-up opened is its list.
fn adopt(nodes: &mut [Node], popup: &Key, before: &HashSet<Key>) {
    let open = nodes.iter().any(|n| n.key == *popup && n.open);
    if !open || nodes.iter().any(|n| n.of.as_ref() == Some(popup)) {
        return;
    }
    let new = |n: &Node| n.control.role == Role::Row && !before.contains(&n.key);
    let mut lists = nodes.iter().filter(|n| new(n)).map(|n| n.list.clone());
    let Some(list) = lists.next().flatten() else { return };
    if lists.any(|l| l.as_ref() != Some(&list)) {
        return;
    }
    for n in nodes.iter_mut().filter(|n| new(n)) {
        n.control.role = Role::Option;
        n.of = Some(popup.clone());
    }
}

impl Session {
    pub(crate) fn new(pid: u32) -> Session {
        Session {
            pid,
            files: apps::files_named(pid),
            folders: apps::shows_folders(pid),
            ids: HashMap::new(),
            nodes: HashMap::new(),
            unfolded: Vec::new(),
            opened: Vec::new(),
            full: Vec::new(),
            tables: None,
            lists: Lists::new(),
            last: None,
            default: None,
            used: None,
            waited: None,
        }
    }

    /// Something is about to be done here.
    pub(crate) fn touch(&mut self, control: Option<Id>) {
        self.last = None;
        self.used = control.and_then(|id| self.nodes.get(&id)).map(|n| n.key.clone());
    }

    /// Files that were opened in this app.
    pub(crate) fn knows<'a>(&mut self, files: impl Iterator<Item = &'a PathBuf>) {
        for file in files {
            if !self.files.contains(file) {
                self.files.push(file.clone());
                self.last = None;
            }
        }
    }

    pub(crate) fn windows(&self) -> Vec<Win> {
        desk::windows_of(self.pid, self.folders)
    }

    pub(crate) fn in_front(&self) -> bool {
        desk::front().is_some_and(|h| desk::owner(h) == self.pid)
    }

    pub(crate) fn read(&mut self, scope: Scope, until: Moment) -> Result<View, No> {
        let (at, heard) = (clock::now(), ears::count(self.pid));
        let still =
            |l: &Last| at.since(l.ended) < FRESH && l.heard == heard && (l.whole || scope == Scope::Visible);
        if let Some(last) = self.last.take().filter(still) {
            let view = last.view.clone();
            self.last = Some(last);
            return Ok(view);
        }
        let windows = self.windows();
        order::lay_behind(self.pid, &windows);
        let waking = pages::wake(self.pid, &windows);
        let held = (scope == Scope::Visible).then(|| self.tables.take()).flatten();
        let whole = held.is_none();
        // Looking again at what is in view, the rows nobody has made yet are the ones known. A look at
        // everything asks for them anew, but where the last one ran out of time it reads on.
        let mut lists = std::mem::take(&mut self.lists);
        lists.retain(|_, (_, all)| scope == Scope::Visible || !*all);
        let mut all = walk(windows.clone(), held, self.used.clone(), lists, self.full.clone(), until)?;
        if self.waited == Some(None) && all.page.is_some() {
            self.waited = None;
        }
        let new = scope == Scope::Whole && self.waited.as_ref() != Some(&all.page);
        if waking || new && pages::loading(&all, &windows) {
            self.await_page(&windows, &mut all, until);
        }
        let loading = pages::loading(&all, &windows);
        let Walk { mut nodes, cut, tables, hidden, named, full, tr, .. } = all;
        self.full = full;
        let long = tables.values().any(|t| t.len() > LONG);
        self.tables = (long && !(whole && hidden)).then_some(tables);
        self.lists = named;
        self.adopt(&mut nodes);
        let mut ids = HashMap::new();
        let numbered: Vec<(Id, Node)> = nodes
            .into_iter()
            .map(|n| {
                let id = self.ids.get(&n.key).copied().unwrap_or_else(fresh);
                ids.insert(n.key.clone(), id);
                (id, n)
            })
            .collect();
        {
            let what = |n: &Node| format!("{:?} {:?} {:?}/{}", n.control.role, n.control.label, n.key.0, n.key.1);
            let alike = |n: &Node, all: &[(Id, Node)]| all.iter().any(|(_, o)| o.control.role == n.control.role && o.control.label == n.control.label && n.control.role.acts());
            let mut said = Vec::new();
            for (id, n) in self.nodes.iter().filter(|(_, n)| !ids.contains_key(&n.key)) {
                if n.control.role == Role::Option || n.control.role == Role::Text { continue; }
                let why = if n.of.is_some() { "its pop-up closed" }
                    else if !windows.iter().any(|w| w.handle == desk::root(n.host)) { "its window is gone from the list" }
                    else if alike(n, &numbered) { "its RUNTIME ID changed" }
                    else if cut { "the read was cut" } else { "not in this read" };
                said.push(format!("DROPPED {id:?} {}: {why}", what(n)));
            }
            for (id, n) in numbered.iter().filter(|(_, n)| !self.ids.contains_key(&n.key)) {
                if n.control.role == Role::Option || n.control.role == Role::Text || self.ids.is_empty() { continue; }
                said.push(format!("NEW NUMBER {id:?} {}", what(n)));
            }
            let short = said.len();
            if short > 0 { said.truncate(6); trace(format!("read {scope:?} began {at:?} cut {cut} loading {loading} waking {waking}: {short} changes: {}\n   windows: {}", said.join("; "), tr.join(" || "))); }
        }
        let mut controls = Vec::new();
        self.nodes.clear();
        for (id, mut node) in numbered {
            node.control.id = id;
            node.control.of = node.of.as_ref().and_then(|k| ids.get(k)).copied();
            controls.push(node.control.clone());
            if self.unfolded.contains(&id) && !node.open {
                for option in classic::options(&node) {
                    let id = self.ids.get(&option.key).copied().unwrap_or_else(fresh);
                    ids.insert(option.key.clone(), id);
                    let control = Control { id, of: Some(node.control.id), ..option.control.clone() };
                    controls.push(control.clone());
                    self.nodes.insert(id, Node { control, ..option });
                }
            }
            self.nodes.insert(id, node);
        }
        self.unfolded.retain(|id| self.nodes.contains_key(id));
        self.ids = ids;
        let default = controls.iter().find(|c| c.role == Role::Button && self.presses_with_return(c.id));
        let default = default.map(|c| c.id).or(self.default).filter(|id| self.nodes.contains_key(id));
        let (focus, files) = (self.focus(&windows), self.open_files(&windows));
        let view = View { at, focus, default, files, cut, loading, controls };
        self.last = Some(Last { view: view.clone(), ended: clock::now(), heard, whole });
        Ok(view)
    }

    /// Reads on until the page says it has loaded, and has stopped growing.
    fn await_page(&mut self, windows: &[Win], all: &mut Walk, until: Moment) {
        let mut size = pages::size(all);
        let mut again = clock::now() + quirks::MISSED;
        let mut renewed = false;
        ears::until(self.pid, clock::left(until), || {
            let Ok(now) = walk(windows.to_vec(), None, None, Lists::new(), self.full.clone(), until) else {
                return true;
            };
            *all = now;
            let was = std::mem::replace(&mut size, pages::size(all));
            // One that has loaded and still has nothing in it after that is empty.
            let mut empty = false;
            if size == 0 && clock::left(again).is_zero() {
                empty = renewed;
                renewed = true;
                preview::anew();
                again = clock::now() + quirks::MISSED;
            }
            !pages::loading(all, windows) && (empty || size > 0 && size == was)
        });
        if pages::loading(all, windows) {
            self.waited = Some(all.page.clone());
        }
    }

    /// Some apps show a pop-up's options somewhere else: in a window of their own, or further down the
    /// page. The options of one that was opened before are not those of the next.
    fn adopt(&self, nodes: &mut [Node]) {
        self.opened.iter().for_each(|(popup, before)| adopt(nodes, popup, before));
    }

    /// Notes which lists there are before a pop-up opens.
    pub(crate) fn opens(&mut self, popup: &Node) {
        let rows = self.nodes.values().filter(|n| matches!(n.control.role, Role::Row | Role::Option));
        let before = rows.map(|n| n.key.clone()).collect();
        // One that a page draws can stay open while the next one opens.
        self.opened.retain(|(k, _)| *k != popup.key && self.nodes.values().any(|n| n.key == *k && n.open));
        self.opened.insert(0, (popup.key.clone(), before));
    }

    fn presses_with_return(&self, id: Id) -> bool {
        self.nodes.get(&id).is_some_and(read::is_default)
    }

    /// Sees that the button Return would press is the one the last view named. Asking for it with every
    /// read would add a quarter to each.
    pub(crate) fn sure_of_default(&mut self) -> Result<(), No> {
        if self.nodes.values().any(read::is_default) {
            return Ok(());
        }
        let buttons = self.nodes.values().filter(|n| n.control.role == Role::Button && !n.control.in_page());
        let found = buttons.filter(|n| read::says_default(n)).map(|n| n.control.id).next();
        if found.is_none() && self.nodes.values().any(|n| n.control.role == Role::Dialog) {
            return Err(No::Cannot("that dialog doesn't say which button Return presses; click it instead"));
        }
        if std::mem::replace(&mut self.default, found) == found { Ok(()) } else { Err(No::Changed) }
    }

    /// Which control has the app's focus. An app behind others has one too.
    pub(crate) fn focus(&self, windows: &[Win]) -> Option<Id> {
        let page = |n: &&Node| n.focused && n.control.in_page() && n.control.role.acts();
        let Some(window) = desk::focus_of(windows.first()?.handle) else {
            // A browser behind others has no window with the focus, and its page still has a control.
            return self.nodes.values().find(page).map(|n| n.control.id);
        };
        let has = |n: &&Node| n.window == window && n.control.role.acts();
        let drawn = |n: &&Node| n.focused && n.control.role.acts();
        let node = self.nodes.values().find(has).or_else(|| self.nodes.values().find(drawn));
        // A list isn't told, only its rows are. Keys pressed in one go to the row that is selected.
        let mut rows = self.nodes.values().filter(|n| n.host == window && n.control.selected);
        let row = rows.next().filter(|n| n.control.role == Role::Row && rows.next().is_none());
        Some(node.or(row).map_or(ELSEWHERE, |n| n.control.id))
    }

    /// The control as it is now, if it still is what was judged.
    pub(crate) fn same(&self, control: &Control) -> Result<Node, No> {
        let Some(node) = self.nodes.get(&control.id) else {
            trace(format!("GONE {:?} {:?} {:?}: no such number", control.id, control.role, control.label));
            return Err(No::Gone);
        };
        let read = || {
            read::again(node).filter(|n| !n.element.unmade()).or_else(|| {
                node.element.realize();
                read::again(node)
            })
        };
        let now = if classic::is_option(node) { classic::again(node) } else { read() };
        let Some(now) = now else {
            let k = node.element.again().map(|e| (e.number_in_system(), read::sort(&e).0));
            trace(format!("GONE {:?} {:?} {:?}: had key {:?}, now {k:?}", control.id, control.role, control.label, node.key));
            return Err(No::Gone);
        };
        let is = &now.control;
        if is.role != control.role || is.label != control.label || is.secure != control.secure {
            return Err(No::Changed);
        }
        if is.disabled { Err(No::Disabled) } else { Ok(now) }
    }

    /// The files known to be open here. The system doesn't say which file a window shows, so only those
    /// the app was started with, or that were opened through here, are known.
    fn open_files(&self, windows: &[Win]) -> Vec<File> {
        let titles: Vec<String> = windows.iter().map(|w| desk::title(w.handle).to_lowercase()).collect();
        let shown = |p: &&PathBuf| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            !name.is_empty() && titles.iter().any(|t| t.contains(&name))
        };
        let file = |p: &PathBuf| {
            let written = clock::at(p.metadata().ok()?.modified().ok()?);
            Some(File { path: p.to_string_lossy().into_owned(), written })
        };
        self.files.iter().filter(shown).filter_map(file).collect()
    }
}

/// Throwaway.
pub(crate) fn trace(line: String) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("C:/thirdhand-trace.txt") {
        let _ = writeln!(f, "{:?} {line}", clock::now());
    }
}
