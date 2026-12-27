//! A named pipe only this user can open: the Windows stand-in for the Mac's socket.
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::*;
use windows::core::{HSTRING, PWSTR};

/// Reads and writes go on at the same time, which a pipe allows only in overlapped mode.
pub struct Pipe(HANDLE);
unsafe impl Send for Pipe {}
unsafe impl Sync for Pipe {}
impl Drop for Pipe {
    fn drop(&mut self) { unsafe { CloseHandle(self.0).ok() }; }
}

fn sid_text(sid: PSID) -> Option<String> {
    unsafe {
        let mut s = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut s).ok()?;
        let t = s.to_string().ok();
        LocalFree(Some(HLOCAL(s.0 as _)));
        t
    }
}

pub fn me() -> String {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).expect("own token");
        let mut b = [0u64; 32];
        let mut n = 0;
        GetTokenInformation(token, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n).expect("own user");
        CloseHandle(token).ok();
        sid_text((*(b.as_ptr() as *const TOKEN_USER)).User.Sid).expect("own SID")
    }
}
/// Each copy of the program has its own, so building and testing one doesn't end another that agents are using.
fn name() -> HSTRING {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase().hash(&mut h);
    HSTRING::from(format!(r"\\.\pipe\thirdhand-{}-{:016x}", me(), h.finish()))
}

impl Pipe {
    fn io(&self, go: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>) -> Option<usize> {
        unsafe {
            let event = CreateEventW(None, true, false, None).ok()?;
            let mut o = OVERLAPPED { hEvent: event, ..Default::default() };
            let mut n = 0;
            let ok = match go(&mut o) {
                Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => false,
                _ => GetOverlappedResult(self.0, &o, &mut n, true).is_ok(),
            };
            CloseHandle(event).ok();
            ok.then_some(n as usize)
        }
    }
    /// None once the other end is gone.
    pub fn read(&self, b: &mut [u8]) -> Option<usize> {
        self.io(|o| unsafe { ReadFile(self.0, Some(b), None, Some(o)) }).filter(|n| *n > 0)
    }
    pub fn write(&self, mut b: &[u8]) -> bool {
        while !b.is_empty() {
            match self.io(|o| unsafe { WriteFile(self.0, Some(b), None, Some(o)) }) {
                Some(n) if n > 0 => b = &b[n..],
                _ => return false,
            }
        }
        true
    }
    /// Call `each` with every newline-ended line.
    pub fn lines(&self, mut each: impl FnMut(&[u8])) {
        let (mut held, mut buf) = (Vec::new(), vec![0; 65536]);
        while let Some(n) = self.read(&mut buf) {
            held.extend_from_slice(&buf[..n]);
            while let Some(end) = held.iter().position(|b| *b == 10) {
                let line: Vec<u8> = held.drain(..=end).collect();
                if line.len() > 1 { each(&line[..end]) }
            }
            if held.len() > 4_000_000 { return }
        }
    }
}

/// None if nobody serves.
pub fn connect() -> Option<Pipe> {
    let name = name();
    for _ in 0..20 {
        let r = unsafe {
            CreateFileW(&name, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None)
        };
        match r {
            Ok(h) => {
                let p = Pipe(h);
                // Someone else could have taken the name first.
                let mut owner = PSID::default();
                let mut sd = PSECURITY_DESCRIPTOR::default();
                return unsafe {
                    let ok = GetSecurityInfo(h, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, Some(&mut sd)).is_ok()
                        && sid_text(owner) == Some(me());
                    LocalFree(Some(HLOCAL(sd.0)));
                    ok.then_some(p)
                };
            }
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => { unsafe { WaitNamedPipeW(&name, 500).ok().ok() }; }
            Err(_) => return None,
        }
    }
    None
}

/// Serve on this thread. Returns at once if another process already does.
pub fn listen(each: impl Fn(Pipe)) -> Result<(), String> {
    let (name, me) = (name(), me());
    let mut sd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(format!("O:{me}D:P(A;;GA;;;{me})")), SDDL_REVISION_1, &mut sd, None).map_err(|e| e.to_string())?;
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
        let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
        loop {
            let h = CreateNamedPipeW(&name, PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first,
                PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, Some(&sa));
            if h == INVALID_HANDLE_VALUE {
                if first.0 != 0 { return Err("the pipe is taken".into()) }
                std::thread::sleep(std::time::Duration::from_millis(50));
                continue;
            }
            first = FILE_FLAGS_AND_ATTRIBUTES(0);
            let p = Pipe(h);
            let came = p.io(|o| match ConnectNamedPipe(h, Some(o)) {
                Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => { SetEvent((*o).hEvent).ok(); (*o).Internal = 0; Ok(()) }
                r => r,
            });
            if came.is_some() { each(p) }
        }
    }
}
