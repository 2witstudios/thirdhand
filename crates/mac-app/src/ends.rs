//! What the system tells the process that stays: that it should end, and that something in the shared folder is new.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// What happened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum News {
    /// launchd wants it to end.
    End,
    /// A file came into the folder or left it.
    Folder,
}

/// Where the news come from.
pub struct Ear(libc::c_int);

extern "C" fn nothing(_: libc::c_int) {}

fn one(ident: usize, filter: i16, fflags: u32) -> libc::kevent {
    let flags = libc::EV_ADD | libc::EV_CLEAR;
    libc::kevent { ident, filter, flags, fflags, data: 0, udata: std::ptr::null_mut() }
}

impl Ear {
    /// Listens from now on. Before anything is served, so that nothing is missed.
    pub fn on(folder: &Path) -> Result<Ear, String> {
        let why = || std::io::Error::last_os_error().to_string();
        let path = CString::new(folder.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        // A handler that does nothing, not `SIG_IGN`: programs we start would go on ignoring it.
        let handler = nothing as extern "C" fn(libc::c_int);
        // SAFETY: the handler does nothing, so it may run at any time.
        unsafe { libc::signal(libc::SIGTERM, handler as libc::sighandler_t) };
        // SAFETY: the path ends with a zero. The file stays open for as long as the process lives, as it has to.
        let (folder, queue) =
            unsafe { (libc::open(path.as_ptr(), libc::O_EVTONLY | libc::O_CLOEXEC), libc::kqueue()) };
        let Ok(folder) = usize::try_from(folder) else { return Err(why()) };
        if queue < 0 {
            return Err(why());
        }
        let wanted = [
            one(libc::SIGTERM as usize, libc::EVFILT_SIGNAL, 0),
            one(folder, libc::EVFILT_VNODE, libc::NOTE_WRITE),
        ];
        // SAFETY: two events are there to be read, and none is asked for.
        let said =
            unsafe { libc::kevent(queue, wanted.as_ptr(), 2, std::ptr::null_mut(), 0, std::ptr::null()) };
        if said < 0 { Err(why()) } else { Ok(Ear(queue)) }
    }

    /// Waits for the next.
    pub fn next(&self) -> News {
        loop {
            let mut got = one(0, 0, 0);
            // SAFETY: there is room for the one event asked for.
            let n = unsafe { libc::kevent(self.0, std::ptr::null(), 0, &mut got, 1, std::ptr::null()) };
            match (n, got.filter) {
                (1, libc::EVFILT_SIGNAL) => return News::End,
                (1, libc::EVFILT_VNODE) => return News::Folder,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hears_a_file_come_and_go_and_the_wish_to_end() {
        let folder = std::env::temp_dir().join(format!("thirdhand-ear-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let ear = Ear::on(&folder).unwrap();
        std::fs::write(folder.join("stopped"), "").unwrap();
        assert_eq!(ear.next(), News::Folder);
        std::fs::remove_file(folder.join("stopped")).unwrap();
        assert_eq!(ear.next(), News::Folder);
        // SAFETY: to this process, which has a handler for it by now.
        unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        assert_eq!(ear.next(), News::End);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
