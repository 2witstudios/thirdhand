//! The way from the short-lived processes to the one that stays: a named pipe that only this user can open.

use std::io::{self, Read, Write};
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

struct Handle(HANDLE);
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

    /// The process at the other end.
    pub fn client(&self) -> Option<u32> {
        let mut pid = 0;
        // SAFETY: writes to a number of ours.
        unsafe { GetNamedPipeClientProcessId(self.0.0, &mut pid) }.ok().map(|()| pid)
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

/// This user, as the system writes them.
fn me() -> Result<String> {
    let mut token = HANDLE::default();
    let (mut b, mut n) = ([0u64; 32], 0);
    // SAFETY: the buffer is passed with its length, and holds what is asked for once that succeeds.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = Handle(token);
        let size = size_of_val(&b) as u32;
        GetTokenInformation(token.0, TokenUser, Some(b.as_mut_ptr().cast()), size, &mut n)?;
        written((*b.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

/// Each copy of the program has a pipe of its own, so building and testing one doesn't end another.
fn name(user: &str) -> HSTRING {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut place = DefaultHasher::new();
    std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase().hash(&mut place);
    HSTRING::from(format!(r"\\.\pipe\thirdhand-{user}-{:016x}", place.finish()))
}

/// Joins the process that stays, if there is one.
pub fn connect() -> Option<Pipe> {
    let me = me().ok()?;
    let name = name(&me);
    let how = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    let access = GENERIC_READ.0 | GENERIC_WRITE.0;
    for _ in 0..20 {
        // SAFETY: the name outlives the call.
        match unsafe { CreateFileW(&name, access, FILE_SHARE_NONE, None, OPEN_EXISTING, how, None) } {
            Ok(h) => {
                let pipe = Pipe(Arc::new(Handle(h)));
                // Someone else could have taken the name first.
                return (owner(h).ok()? == me).then_some(pipe);
            }
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                // SAFETY: as above.
                let _ = unsafe { WaitNamedPipeW(&name, 500) };
            }
            Err(_) => return None,
        }
    }
    None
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
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    loop {
        let open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first;
        let how = PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS;
        // SAFETY: the name and the attributes outlive the call.
        let h = unsafe {
            CreateNamedPipeW(&name, open, how, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, Some(&safe))
        };
        if h.is_invalid() {
            let why = io::Error::last_os_error();
            if first.0 != 0 {
                return Err(why);
            }
            // The system is out of something for the moment.
            let (_keep, never) = std::sync::mpsc::channel::<()>();
            let _ = never.recv_timeout(Duration::from_millis(50));
            continue;
        }
        first = FILE_FLAGS_AND_ATTRIBUTES(0);
        let _ = OURS.set(());
        let pipe = Pipe(Arc::new(Handle(h)));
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
        if came.is_ok() {
            each(pipe);
        }
    }
}
