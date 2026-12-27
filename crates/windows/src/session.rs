//! What is known of one running app: the numbers of its controls, and which lists were asked for.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use hands::{Control, File, Id, Moment, Role, Scope, View};

use crate::desk::Win;
use crate::read::{self, Key, Node, Tables, Walk};
use crate::{No, apps, classic, clock, desk, ears, pages, preview, quirks, uia};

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
    /// The pop-up last opened, and the rows that were there before.
    opened: Option<(Key, HashSet<Key>)>,
    /// The rows of long tables, if reading only what is in view loses nothing else.
    tables: Option<Tables>,
    last: Option<Last>,
}

/// Numbers are never used twice, so an old one can't mean another control.
fn fresh() -> Id {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Id(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Reads the windows on another thread and waits for it no longer than until then: an app can stop
/// answering halfway, and UI Automation then holds its caller for more than a second.
fn walk(windows: Vec<Win>, held: Option<Tables>, until: Moment) -> Result<Walk, No> {
    let (tell, done) = channel();
    std::thread::spawn(move || {
        let near = held.is_some();
        let mut walk = Walk::new(held);
        let read = windows.iter().try_for_each(|w| {
            if !desk::answers(w.handle, until) {
                return Err(No::Hung);
            }
            match uia::window(w.handle, near) {
                Ok(root) => read::everything(&mut walk, &root),
                // Closed since they were listed.
                Err(_) if desk::class(w.handle).is_empty() => {}
                Err(_) => return Err(No::Hung),
            }
            Ok(())
        });
        let _ = tell.send(read.map(|()| walk));
    });
    done.recv_timeout(clock::left(until)).unwrap_or(Err(No::Hung))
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
            opened: None,
            tables: None,
            last: None,
        }
    }

    /// Something is about to be done here.
    pub(crate) fn touch(&mut self) {
        self.last = None;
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
        let waking = pages::wake(self.pid, &windows);
        let held = (scope == Scope::Visible).then(|| self.tables.take()).flatten();
        let whole = held.is_none();
        let mut all = walk(windows.clone(), held, until)?;
        if waking {
            self.await_page(&windows, &mut all, until);
        }
        let Walk { mut nodes, cut, tables, hidden, .. } = all;
        let long = tables.values().any(|t| t.len() > LONG);
        self.tables = (long && !(whole && hidden)).then_some(tables);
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
        let default = default.map(|c| c.id);
        let (focus, files) = (self.focus(&windows), self.open_files(&windows));
        let view = View { at, focus, default, files, cut, controls };
        self.last = Some(Last { view: view.clone(), ended: clock::now(), heard, whole });
        Ok(view)
    }

    /// Reads on until the page is there and has stopped growing.
    fn await_page(&self, windows: &[Win], all: &mut Walk, until: Moment) {
        let mut size = pages::size(all);
        let mut again = clock::now() + quirks::MISSED;
        ears::until(self.pid, clock::left(until), || {
            let Ok(now) = walk(windows.to_vec(), None, until) else { return true };
            *all = now;
            let was = std::mem::replace(&mut size, pages::size(all));
            if size == 0 && clock::left(again).is_zero() {
                preview::anew();
                again = clock::now() + quirks::MISSED;
            }
            size > 0 && size == was
        });
    }

    /// Some apps show a pop-up's options somewhere else: in a window of their own, or further down the
    /// page. The one list that wasn't there before the pop-up opened is its list.
    fn adopt(&self, nodes: &mut [Node]) {
        let Some((popup, before)) = &self.opened else { return };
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

    /// Notes which lists there are before a pop-up opens.
    pub(crate) fn opens(&mut self, popup: &Node) {
        let rows = self.nodes.values().filter(|n| n.control.role == Role::Row);
        self.opened = Some((popup.key.clone(), rows.map(|n| n.key.clone()).collect()));
    }

    fn presses_with_return(&self, id: Id) -> bool {
        self.nodes.get(&id).is_some_and(read::is_default)
    }

    /// Which control has the app's focus. An app behind others has one too.
    pub(crate) fn focus(&self, windows: &[Win]) -> Option<Id> {
        let page = |n: &&Node| n.focused && n.control.page && n.control.role.acts();
        let Some(window) = desk::focus_of(windows.first()?.handle) else {
            // A browser behind others has no window with the focus, and its page still has a control.
            return self.nodes.values().find(page).map(|n| n.control.id);
        };
        let has = |n: &&Node| n.window == window && n.control.role.acts();
        let drawn = |n: &&Node| n.focused && n.control.role.acts();
        let node = self.nodes.values().find(has).or_else(|| self.nodes.values().find(drawn));
        Some(node.map_or(ELSEWHERE, |n| n.control.id))
    }

    /// The control as it is now, if it still is what was judged.
    pub(crate) fn same(&self, control: &Control) -> Result<Node, No> {
        let node = self.nodes.get(&control.id).ok_or(No::Gone)?;
        let now = if classic::is_option(node) { classic::again(node) } else { read::again(node) };
        let now = now.ok_or(No::Gone)?;
        let is = &now.control;
        if is.role != control.role || is.label != control.label || is.secure != control.secure {
            return Err(No::Changed);
        }
        if is.disabled { Err(No::Disabled) } else { Ok(now) }
    }

    /// The files known to be open here. The system doesn't say which file a window shows, so only those
    /// the app was started with are known.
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
