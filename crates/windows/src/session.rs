//! What is known of one running app: the numbers of its controls, and which lists were asked for.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use engine::hands::{Action, Moment, Scope};
use engine::view::{Asked, Control, File, FileWindow, Id, Role, View};

use windows::Win32::UI::Accessibility::{UIA_NamePropertyId, UIA_PaneControlTypeId};

use crate::desk::Win;
use crate::popups::Popups;
use crate::read::{self, Key, Node, Walk};
use crate::rows::{Lists, Tables};
use crate::{No, apps, boxes, classic, clock, desk, ears, files, order, pages, preview, quirks, uia};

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
    /// The pop-ups that were opened here. A page can leave one open.
    pub(crate) popups: Popups,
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
    /// The pop-up that isn't opened before the person has paused, and since when.
    pub(crate) waits: Option<(Key, Moment)>,
    /// The windows for opening files as they were read last, and who asked for them.
    file_windows: Vec<FileWindow>,
    pub(crate) asked: Asked<isize>,
    /// The window of the control something was last done to. The keys that follow are meant for it.
    pub(crate) worked: isize,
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
        let asks = windows.iter().any(|w| boxes::read(w.handle).is_some());
        let mut walk = Walk::new(held, used, lists, until);
        let read = windows.iter().try_for_each(|w| {
            if let Some(all) = boxes::read(w.handle) {
                walk.seen.extend(all.iter().map(|n| n.key.0.clone()));
                walk.nodes.extend(all);
                return Ok(());
            }
            // Until its box is closed, the app may be at a request it was given before.
            if asks && !uia::answers(w.handle, quirks::BESIDE) {
                walk.cut = true;
                walk.silent.push(w.handle);
                return Ok(());
            }
            // None of a window that closed since they were listed.
            let Some(root) = root(w, near, full.contains(&w.handle), until)? else { return Ok(()) };
            walk.full.extend(says(&root).then_some(w.handle));
            read::everything(&mut walk, &root);
            Ok(())
        });
        let _ = tell.send(read.map(|()| walk));
    });
    done.recv_timeout(clock::left(until)).unwrap_or(Err(No::Hung))
}

/// Whether there is anything in it but frames without a name.
fn says(e: &uia::Element) -> bool {
    let own = |k| read::sort(k) != UIA_PaneControlTypeId || !k.text(UIA_NamePropertyId).is_empty();
    e.kids().iter().any(|k| own(k) || says(k))
}

/// Where reading a window begins. Nothing if it closed. One that was `full` and says nothing is asked again.
fn root(w: &Win, near: bool, full: bool, until: Moment) -> Result<Option<uia::Element>, No> {
    let (mut root, most) = (None, quirks::CLOSING.min(clock::left(until)));
    let ask = |near| desk::answers(w.handle, until).then(|| uia::window(w.handle, near).ok())?;
    let known = ears::until(w.pid, most, || {
        root = ask(near);
        if full && root.as_ref().is_some_and(|r| !says(r)) {
            // All of it can be out of view. And by now it can have everything again.
            root = ask(false).filter(says).and_then(|_| ask(near));
        }
        root.is_some() || !desk::shown(w.handle)
    });
    if known { Ok(root) } else { full.then(|| ask(near)).flatten().map(Some).ok_or(No::Hung) }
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
            popups: Popups::default(),
            full: Vec::new(),
            tables: None,
            lists: Lists::new(),
            last: None,
            default: None,
            used: None,
            waited: None,
            waits: None,
            file_windows: Vec::new(),
            asked: Asked::default(),
            worked: 0,
        }
    }

    /// Something is about to be done here.
    pub(crate) fn touch(&mut self, control: Option<Id>) {
        self.last = None;
        self.used = control.and_then(|id| self.nodes.get(&id)).map(|n| n.key.clone());
        self.popups.done_to(self.used.as_ref());
    }

    /// The files it would open are looked at again right before, since a link can lead elsewhere by now.
    pub(crate) fn still_opens(&mut self, action: &Action) -> Result<(), No> {
        if files::windows(self.pid, &self.nodes, &mut self.asked) != self.file_windows {
            return Err(No::Changed);
        }
        self.asked.before(action, clock::now());
        Ok(())
    }

    pub(crate) fn worked_in(&mut self, control: Option<&Control>) {
        let node = control.and_then(|c| self.nodes.get(&c.id));
        self.worked = node.map_or(self.worked, |n| n.host);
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
        let Walk { mut nodes, cut, tables, hidden, named, full, silent, .. } = all;
        self.full.retain(|w| silent.contains(w));
        self.full.extend(full);
        let long = tables.values().any(|t| t.len() > LONG);
        self.tables = (long && !(whole && hidden)).then_some(tables);
        self.lists = named;
        self.popups.person(|since| crate::used::since(self.pid, since));
        self.popups.adopt(&mut nodes);
        // A window that says nothing now has the same controls once it speaks again.
        let mut ids = if silent.is_empty() { HashMap::new() } else { self.ids.clone() };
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
        let default = default.map(|c| c.id).or(self.default).filter(|id| self.nodes.contains_key(id));
        let (focus, files) = (self.focus(&windows), self.open_files(&windows));
        let file_windows = files::windows(self.pid, &self.nodes, &mut self.asked);
        self.file_windows.clone_from(&file_windows);
        let view = View { at, focus, default, files, file_windows, cut, loading, controls };
        self.last = Some(Last { view: view.clone(), ended: clock::now(), heard, whole });
        Ok(view)
    }

    /// Reads on until the page says it has loaded, and has stopped growing.
    fn await_page(&mut self, windows: &[Win], all: &mut Walk, until: Moment) {
        let mut size = pages::size(all);
        let mut again = clock::now() + quirks::MISSED;
        let mut renewed = false;
        ears::until(self.pid, clock::left(until), || {
            let (these, none) = (windows.to_vec(), Vec::new());
            let Ok(now) = walk(these, None, None, Lists::new(), none, until) else { return true };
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

    /// Notes which lists there are before a pop-up opens.
    pub(crate) fn opens(&mut self, popup: &Node) {
        let since = ears::tick().saturating_sub(quirks::THEIRS.as_millis() as u64);
        let rows = self.nodes.values().filter(|n| matches!(n.control.role, Role::Row | Role::Option));
        self.popups.opens(&popup.key, rows.map(|n| (&n.key, n.list.as_ref())), since);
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
        // The field in a box with a list isn't told, only the box is.
        let inside =
            |n: &Node| n.control.role == Role::Combo && classic::field(n).is_some_and(|(f, _)| f == window);
        let has = |n: &&Node| n.control.role.acts() && (n.window == window || inside(n));
        let drawn = |n: &&Node| n.focused && n.control.role.acts();
        let node = self.nodes.values().find(has).or_else(|| self.nodes.values().find(drawn));
        // A list isn't told, only its rows are. Keys pressed in one go to the row that is selected.
        let mut rows = self.nodes.values().filter(|n| n.host == window && n.control.selected);
        let row = rows.next().filter(|n| n.control.role == Role::Row && rows.next().is_none());
        Some(node.or(row).map_or(ELSEWHERE, |n| n.control.id))
    }

    /// A row that its list makes only in view is made. What stood for it can turn out to be another row, so then the one of its name is
    /// looked for, once, and takes its number. If there isn't exactly one, all stays as it is, and [`same`](Self::same) refuses it.
    pub(crate) fn brings_into_view(&mut self, row: &Control) {
        let Some(node) = self.nodes.get(&row.id).filter(|n| !row.label.is_empty() && n.element.0.is_some())
        else {
            return;
        };
        let is = |n: &Node| n.control.label == row.label && !n.element.unmade();
        let say = |n: Option<Node>| n.map(|n| (n.control.label.clone(), n.element.unmade(), n.key.0.clone()));
        crate::clock::trace(&format!("ROW {} key {:?}: at first {:?}", row.label, node.key, say(read::again(node))));
        if read::again(node).is_some_and(|n| is(&n)) {
            return;
        }
        node.element.realize();
        crate::clock::trace(&format!("ROW realized: {:?}", say(read::again(node))));
        if read::again(node).is_some_and(|n| is(&n)) {
            return;
        }
        let found = node.element.beside_it(&row.label);
        crate::clock::trace(&format!("ROW beside: {:?}", found.as_ref().map(|f| (f.number_in_system(), f.unmade()))));
        let Some(found) = found else { return };
        let found = Node { key: (found.number_in_system(), node.key.1), element: found, ..node.clone() };
        crate::clock::trace(&format!("ROW found as {:?}, read {:?}", found.key, say(read::again(&found))));
        let Some(mut now) = read::again(&found).filter(is) else { return };
        now.control.id = row.id;
        self.ids.retain(|_, id| *id != row.id);
        self.ids.insert(now.key.clone(), row.id);
        self.nodes.insert(row.id, now);
    }

    /// The control as it is now, if it still is what was judged.
    pub(crate) fn same(&self, control: &Control) -> Result<Node, No> {
        let node = self.nodes.get(&control.id).ok_or(No::Gone)?;
        let read = || {
            read::again(node).filter(|n| !n.element.unmade()).or_else(|| {
                node.element.realize();
                read::again(node)
            })
        };
        let now = match node.element.0 {
            None => boxes::again(node, &self.nodes),
            _ if classic::is_option(node) => classic::again(node),
            _ => read(),
        };
        let now = now.ok_or(No::Gone)?;
        let is = &now.control;
        if is.role == Role::Row {
            crate::clock::trace(&format!("ROW same: {} wants {} key {:?}", is.label, control.label, now.key));
        }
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
