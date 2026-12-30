//! The way from the short-lived processes to the one that stays: a named pipe that only this user can open.

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess, OpenProcessToken, SetEvent};
use windows::core::{HSTRING, PWSTR, Result};

use crate::{programs, signed};

pub(crate) struct Handle(pub(crate) HANDLE);
// SAFETY: a pipe opened for overlapped use may be read and written by several threads at once.
unsafe impl Send for Handle {}
// SAFETY: as above.
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, and this is its last use.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// One end of a connection. Copies are the same end; it closes with the last of them.
#[derive(Clone)]
pub struct Pipe(Arc<Handle>);

impl Pipe {
    /// Begins something and waits for it to end. Reading and writing may go on at the same time.
    fn io(&self, begin: impl FnOnce(HANDLE, *mut OVERLAPPED) -> Result<()>) -> Result<usize> {
        // SAFETY: the structure and whatever `begin` points at stay until the result is there.
        unsafe {
            let event = Handle(CreateEventW(None, true, false, None)?);
            let mut state = OVERLAPPED { hEvent: event.0, ..Default::default() };
            match begin(self.0.0, &mut state) {
                Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Err(e),
                _ => {}
            }
            let mut n = 0;
            GetOverlappedResult(self.0.0, &state, &mut n, true)?;
            Ok(n as usize)
        }
    }

    /// For the tests: one whose other end is this very process.
    #[doc(hidden)]
    pub fn to_itself() -> Option<Pipe> {
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = HSTRING::from(format!(r"\\.\pipe\thirdhand-itself-{}-{n}", std::process::id()));
        let open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
        // SAFETY: the name outlives the call.
        let one = unsafe { CreateNamedPipeW(&name, open, PIPE_TYPE_BYTE, 1, 64, 64, 0, None) };
        let one = Pipe(Arc::new(Handle(one)));
        // The other end isn't needed: Windows keeps who opened it.
        join(&name, GENERIC_READ.0 | GENERIC_WRITE.0, 1).ok().flatten().map(|_| one)
    }

    /// The process at the other end.
    pub fn client(&self) -> Option<u32> {
        let mut pid = 0;
        // SAFETY: writes to a number of ours.
        unsafe { GetNamedPipeClientProcessId(self.0.0, &mut pid) }.ok().map(|()| pid)
    }

    /// Ends the connection for both sides, from the end that serves.
    pub fn close(&self) {
        // SAFETY: the handle is open as long as this is.
        let _ = unsafe { DisconnectNamedPipe(self.0.0) };
    }

    /// The process that serves it.
    pub fn server(&self) -> Option<u32> {
        let mut pid = 0;
        // SAFETY: the handle is open as long as this is, and the number lives here.
        unsafe { GetNamedPipeServerProcessId(self.0.0, &mut pid) }.ok().map(|()| pid)
    }
}

impl Read for Pipe {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        // SAFETY: the buffer outlives the read, which `io` waits for.
        let read = self.io(|h, state| unsafe { ReadFile(h, Some(into), None, Some(state)) });
        // The other end is gone: the end of what it had to say.
        let over = |e: &windows::core::Error| e.code() == ERROR_BROKEN_PIPE.to_hresult();
        read.or_else(|e| if over(&e) { Ok(0) } else { Err(e.into()) })
    }
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // SAFETY: the bytes outlive the write, which `io` waits for.
        self.io(|h, state| unsafe { WriteFile(h, Some(bytes), None, Some(state)) }).map_err(Into::into)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn written(user: PSID) -> Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: the system makes the text, and it is freed once, after it was copied.
    unsafe {
        ConvertSidToStringSidW(user, &mut text)?;
        let copy = text.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(copy)
    }
}

/// What says whose this process is.
pub(crate) fn token() -> Result<Handle> {
    let mut token = HANDLE::default();
    // SAFETY: writes to a handle of ours.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)? };
    Ok(Handle(token))
}

/// This user, as the system writes them.
fn me() -> Result<String> {
    let token = token()?;
    let (mut b, mut n) = ([0u64; 32], 0);
    // SAFETY: the buffer is passed with its length, and holds what is asked for once that succeeds.
    unsafe {
        let size = size_of_val(&b) as u32;
        GetTokenInformation(token.0, TokenUser, Some(b.as_mut_ptr().cast()), size, &mut n)?;
        written((*b.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

/// Where the program is once it was installed, below this account's programs.
const INSTALLED: &str = r"Programs\thirdhand\thirdhand.exe";

/// The installed program has a name that others can know: PurePoint joins it by that (`docs/questions.md`, part 5). Each
/// other copy has a pipe of its own, so building and testing one doesn't end another.
fn name(user: &str) -> HSTRING {
    let this = std::env::current_exe().unwrap_or_default();
    let this = programs::resolved(&this).unwrap_or(this);
    HSTRING::from(named(user, &this, programs::local().map(|local| local.join(INSTALLED)).as_deref()))
}

fn named(user: &str, this: &Path, installed: Option<&Path>) -> String {
    if installed.is_some_and(|installed| programs::same(installed, this)) {
        return format!(r"\\.\pipe\thirdhand-{user}");
    }
    let hash = signed::hash(this.to_string_lossy().to_lowercase().as_bytes()).unwrap_or_default();
    let place: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!(r"\\.\pipe\thirdhand-{user}-{place}")
}

/// What thirdhand up to 0.3.2 called it. An agent that began with one of those goes on asking for that name.
fn former(user: &str) -> HSTRING {
    HSTRING::from(formerly(user, &std::env::current_exe().unwrap_or_default()))
}

fn formerly(user: &str, this: &Path) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut place = DefaultHasher::new();
    this.to_string_lossy().to_lowercase().hash(&mut place);
    format!(r"\\.\pipe\thirdhand-{user}-{:016x}", place.finish())
}

/// Joins the process that stays, if there is one.
pub fn connect() -> Option<Pipe> {
    joins(name)
}

/// Has no process that we start get what we read from and write to.
pub fn keeps_its_own() {
    use std::os::windows::io::AsRawHandle;
    let (from, to, errors) = (io::stdin(), io::stdout(), io::stderr());
    for its in [from.as_raw_handle(), to.as_raw_handle(), errors.as_raw_handle()] {
        // SAFETY: a handle of this process, or none, which Windows refuses.
        let _ = unsafe { SetHandleInformation(HANDLE(its), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) };
    }
}

/// Whether something else has the name, as any account on this PC could: then nobody can serve here.
pub fn is_taken() -> bool {
    me().is_ok_and(|me| taken(&name(&me), &me))
}

/// Our own can be busy, which says nothing of anybody else.
fn taken(name: &HSTRING, me: &str) -> bool {
    match join(name, GENERIC_READ.0 | GENERIC_WRITE.0, 1) {
        Ok(Some(pipe)) => !owner(pipe.0.0).is_ok_and(|owner| owner == me),
        Ok(None) => false,
        Err(why) => why.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// The same by the former name. That may be an older version, or the same process.
pub fn connect_formerly() -> Option<Pipe> {
    joins(former)
}

fn joins(name: fn(&str) -> HSTRING) -> Option<Pipe> {
    let me = me().ok()?;
    let pipe = join(&name(&me), GENERIC_READ.0 | GENERIC_WRITE.0, 20).ok()??;
    // Someone else could have taken the name first.
    (owner(pipe.0.0).ok()? == me).then_some(pipe)
}

/// It can't be told now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unclear;

/// The process that serves the pipe of this name, without a word to it. Nothing if there is none, and an
/// error if that can't be told now.
pub fn serves(name: &str) -> std::result::Result<Option<u32>, Unclear> {
    match join(&HSTRING::from(name), FILE_READ_ATTRIBUTES.0, 2).map_err(|_| Unclear)? {
        Some(pipe) => pipe.server().map(Some).ok_or(Unclear),
        None => Ok(None),
    }
}

/// Opens the pipe, if it is there.
fn join(name: &HSTRING, access: u32, tries: usize) -> Result<Option<Pipe>> {
    let how = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    for _ in 0..tries {
        // SAFETY: the name outlives the call.
        match unsafe { CreateFileW(name, access, FILE_SHARE_NONE, None, OPEN_EXISTING, how, None) } {
            Ok(h) => return Ok(Some(Pipe(Arc::new(Handle(h))))),
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                // SAFETY: as above.
                let _ = unsafe { WaitNamedPipeW(name, 500) };
            }
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(None),
            Err(why) => return Err(why),
        }
    }
    Err(ERROR_PIPE_BUSY.to_hresult().into())
}

fn owner(pipe: HANDLE) -> Result<String> {
    let (mut owner, mut all) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
    // SAFETY: the owner points into the descriptor, which is freed after it was copied.
    unsafe {
        let what = OWNER_SECURITY_INFORMATION;
        let got =
            GetSecurityInfo(pipe, SE_KERNEL_OBJECT, what, Some(&mut owner), None, None, None, Some(&mut all));
        got.ok()?;
        let text = written(owner);
        LocalFree(Some(HLOCAL(all.0)));
        text
    }
}

/// Set once this process is the one that serves.
pub static OURS: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// Gives each connection to `each`, on this thread. Comes back at once if another process already does.
pub fn listen(each: impl Fn(Pipe)) -> io::Result<()> {
    serve(name, each)
}

/// The same for those who ask for the former name.
pub fn listen_formerly(each: impl Fn(Pipe)) -> io::Result<()> {
    serve(former, each)
}

fn serve(name: fn(&str) -> HSTRING, each: impl Fn(Pipe)) -> io::Result<()> {
    let me = me()?;
    let name = name(&me);
    let mut only_me = PSECURITY_DESCRIPTOR::default();
    let rule = HSTRING::from(format!("O:{me}D:P(A;;GA;;;{me})"));
    // SAFETY: the rule outlives the call. What it makes is used until the process ends.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&rule, SDDL_REVISION_1, &mut only_me, None)?;
    }
    let safe = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: only_me.0,
        bInheritHandle: false.into(),
    };
    let one = |first| {
        let open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first;
        let how = PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS;
        // SAFETY: the name and the attributes outlive the call.
        let h = unsafe {
            CreateNamedPipeW(&name, open, how, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, Some(&safe))
        };
        if h.is_invalid() { Err(io::Error::last_os_error()) } else { Ok(Pipe(Arc::new(Handle(h)))) }
    };
    let mut pipe = one(FILE_FLAG_FIRST_PIPE_INSTANCE)?;
    let _ = OURS.set(());
    loop {
        // SAFETY: the state outlives the wait, which `io` makes. Somebody who was quicker than this
        // sets no event, so it is set for them.
        let came = pipe.io(|h, state| unsafe {
            match ConnectNamedPipe(h, Some(state)) {
                Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => {
                    (*state).Internal = 0;
                    SetEvent((*state).hEvent)
                }
                other => other,
            }
        });
        // The next one is there before this one can be gone: without any the name would be free for others, and whoever
        // looks for it would take this for an older version.
        let next = loop {
            if let Ok(next) = one(FILE_FLAGS_AND_ATTRIBUTES(0)) {
                break next;
            }
            // The system is out of something for the moment.
            let (_keep, never) = std::sync::mpsc::channel::<()>();
            let _ = never.recv_timeout(Duration::from_millis(50));
        };
        let gone = std::mem::replace(&mut pipe, next);
        if came.is_ok() {
            each(gone);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/pipe.rs"]
mod tests;
