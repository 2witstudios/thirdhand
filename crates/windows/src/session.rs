//! What is known of one running app: the numbers of its controls, and which lists were asked for.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;

use hands::{Control, File, Id, Moment, Role, View};

use crate::desk::Win;
use crate::read::{self, Key, Node, Walk};
use crate::{No, apps, classic, clock, desk, uia};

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
}

/// Numbers are never used twice, so an old one can't mean another control.
fn fresh() -> Id {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Id(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Reads the windows on another thread and waits for it no longer than until then: an app can stop
/// answering halfway, and UI Automation then holds its caller for more than a second.
fn walk(windows: Vec<Win>, until: Moment) -> Result<Walk, No> {
    let (tell, done) = channel();
    std::thread::spawn(move || {
        let mut walk = Walk::default();
        let read = windows.iter().try_for_each(|w| {
            if !desk::answers(w.handle, until) {
                return Err(No::Hung);
            }
            match uia::window(w.handle) {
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
        }
    }

    pub(crate) fn windows(&self) -> Vec<Win> {
        desk::windows_of(self.pid, self.folders)
    }

    pub(crate) fn in_front(&self) -> bool {
        desk::front().is_some_and(|h| desk::owner(h) == self.pid)
    }

    pub(crate) fn read(&mut self, until: Moment) -> Result<View, No> {
        let at = clock::now();
        let windows = self.windows();
        let Walk { nodes, cut, .. } = walk(windows.clone(), until)?;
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
        Ok(View { at, focus: self.focus(&windows), default, files: self.open_files(&windows), cut, controls })
    }

    fn presses_with_return(&self, id: Id) -> bool {
        self.nodes.get(&id).is_some_and(read::is_default)
    }

    /// Which control has the app's focus. An app behind others has one too.
    pub(crate) fn focus(&self, windows: &[Win]) -> Option<Id> {
        let window = desk::focus_of(windows.first()?.handle)?;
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
