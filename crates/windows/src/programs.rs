//! What Windows says of a program: which one is at the other end of a pipe, where it lies, and which version it is.
//! Nothing here goes by the environment, which whoever starts a program makes up.

use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, FILETIME, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, GetLongPathNameW, VS_FF_PRERELEASE, VS_FIXEDFILEINFO,
    VerQueryValueW,
};
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::GetUserProfileDirectoryW;
use windows::Win32::UI::WindowsAndMessaging::{SHOW_WINDOW_CMD, SW_SHOWNORMAL};
use windows::core::{HSTRING, PWSTR, Result, w};

use crate::pipe::{Handle, Pipe, token};

/// The program at the other end of a pipe. While this is held its number isn't given to another.
pub struct Client {
    process: Handle,
    /// Its number.
    pub number: u32,
    /// When it began, as Windows counts.
    began: u64,
    /// It began only after it had joined, by the clock. Then another has its number, or the clock was set back.
    pub later: bool,
}

impl Client {
    /// To be called as soon as it has joined. Nothing if it has ended since.
    pub fn of(pipe: &Pipe) -> Option<Client> {
        // SAFETY: takes nothing.
        let now = count(unsafe { GetSystemTimePreciseAsFileTime() });
        Client::numbered(pipe.client()?, now)
    }

    /// The process that has this number, if it had begun by then.
    #[doc(hidden)]
    pub fn numbered(number: u32, now: u64) -> Option<Client> {
        let may = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: takes no pointers.
        let process = Handle(unsafe { OpenProcess(may, false, number) }.ok()?);
        let [mut began, mut a, mut b, mut c] = [FILETIME::default(); 4];
        // SAFETY: writes to structures of ours.
        unsafe { GetProcessTimes(process.0, &mut began, &mut a, &mut b, &mut c) }.ok()?;
        let began = count(began);
        let client = Client { process, number, began, later: began > now };
        client.runs().then_some(client)
    }

    /// Its number and when it began, which together are no other's.
    pub fn name(&self) -> [u8; 12] {
        let mut name = [0; 12];
        name[..4].copy_from_slice(&self.number.to_le_bytes());
        name[4..].copy_from_slice(&self.began.to_le_bytes());
        name
    }

    /// Whether it still runs.
    pub fn runs(&self) -> bool {
        !self.ends(Duration::ZERO)
    }

    /// Whether it ends by then. Its file is free after that.
    pub fn ends(&self, within: Duration) -> bool {
        // SAFETY: the handle is ours and open.
        unsafe { WaitForSingleObject(self.process.0, within.as_millis() as u32) != WAIT_TIMEOUT }
    }

    /// The file that it runs, by the name that it has now: an update calls one that still runs something else.
    pub fn file(&self) -> Option<PathBuf> {
        let mut text = [0; 1024];
        let mut long = text.len() as u32;
        // SAFETY: the buffer is passed with its length.
        unsafe {
            let into = PWSTR(text.as_mut_ptr());
            QueryFullProcessImageNameW(self.process.0, PROCESS_NAME_WIN32, into, &mut long).ok()?;
        }
        let file = PathBuf::from(String::from_utf16(text.get(..long as usize)?).ok()?);
        // Windows tells the short name if it was started by that.
        Some(in_full(&file).unwrap_or(file))
    }
}

/// The path without short names. It follows no links: whoever runs elsewhere could put one there afterwards.
fn in_full(path: &Path) -> Option<PathBuf> {
    let mut text = [0; 1024];
    // SAFETY: the buffer is passed with its length.
    let long = unsafe { GetLongPathNameW(&HSTRING::from(path), Some(&mut text)) } as usize;
    String::from_utf16(text.get(..long).filter(|text| !text.is_empty())?).ok().map(PathBuf::from)
}

fn count(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

/// This account's own folder. Windows' known folders follow `USERPROFILE`, and this doesn't.
pub fn profile() -> Option<PathBuf> {
    let token = token().ok()?;
    let mut text = [0; 1024];
    let mut long = text.len() as u32;
    // SAFETY: the buffer is passed with its length.
    unsafe { GetUserProfileDirectoryW(token.0, Some(PWSTR(text.as_mut_ptr())), &mut long) }.ok()?;
    let end = text.iter().position(|c| *c == 0)?;
    String::from_utf16(&text[..end]).ok().map(PathBuf::from)
}

/// The folder where this account's programs are, as Windows names it for one that runs.
pub fn local() -> Option<PathBuf> {
    resolved(&profile()?.join("AppData").join("Local"))
}

/// The path without links, short names and `\\?\`. Nothing if there is no such thing.
pub fn resolved(path: &Path) -> Option<PathBuf> {
    let text = std::fs::canonicalize(path).ok()?.into_os_string().into_string().ok()?;
    let plain = text.strip_prefix(r"\\?\").filter(|rest| rest.as_bytes().get(1) == Some(&b':'));
    Some(plain.unwrap_or(&text).into())
}

/// Starts a program there, with what follows its name on the command line, and says its number. It gets nothing that this
/// process has open, also not what that one got from others without knowing: whoever reads it would wait for its end.
pub fn begin(
    exe: &Path,
    more: &str,
    there: &Path,
    how: PROCESS_CREATION_FLAGS,
    shows: SHOW_WINDOW_CMD,
) -> Result<u32> {
    let line = format!("\"{}\"{more}", exe.display());
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let looks = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: shows.0 as u16,
        ..Default::default()
    };
    let mut started = PROCESS_INFORMATION::default();
    // SAFETY: the command line can be written to and ends with a zero, and both handles are closed here.
    unsafe {
        let (exe, there) = (HSTRING::from(exe), HSTRING::from(there));
        let line = Some(PWSTR(line.as_mut_ptr()));
        CreateProcessW(&exe, line, None, None, false, how, None, &there, &looks, &mut started)?;
        CloseHandle(started.hProcess)?;
        CloseHandle(started.hThread)?;
    }
    Ok(started.dwProcessId)
}

/// Starts this very program once more, to stay when everything around it ends.
pub fn begin_to_stay(exe: &Path, more: &str) -> Result<u32> {
    // No console, a group of its own, and in the ordinary way, also for a caller that is less urgent.
    let alone = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | NORMAL_PRIORITY_CLASS;
    let start = |how| begin(exe, more, &std::env::temp_dir(), how, SW_SHOWNORMAL);
    // Out of the caller's job where that is allowed: ending the job would end it too.
    start(alone | CREATE_BREAKAWAY_FROM_JOB).or_else(|_| start(alone))
}

/// Whether both are the same whole path. Windows makes no difference between upper and lower case.
pub fn same(a: &Path, b: &Path) -> bool {
    let plain = |path: &Path| path.to_str().map(str::to_lowercase);
    plain(a).is_some_and(|a| Some(a) == plain(b))
}

/// The version that a program's file says it is. None if it isn't a release: its maker marks it so.
pub fn version(file: &Path) -> Option<[u16; 3]> {
    let file = HSTRING::from(file);
    // SAFETY: takes a name of ours.
    let long = unsafe { GetFileVersionInfoSizeW(&file, None) };
    let mut all = vec![0u8; long as usize];
    let (mut at, mut size) = (std::ptr::null_mut(), 0);
    // SAFETY: the buffer is passed with its length. What is found lies in it, and is as long as it says.
    unsafe {
        GetFileVersionInfoW(&file, None, long, all.as_mut_ptr().cast()).ok()?;
        let found = VerQueryValueW(all.as_ptr().cast(), w!("\\"), &mut at, &mut size).as_bool();
        if !found || (size as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        released(&at.cast::<VS_FIXEDFILEINFO>().read_unaligned())
    }
}

/// The mark counts whatever the mask beside it says.
fn released(about: &VS_FIXEDFILEINFO) -> Option<[u16; 3]> {
    let (high, low) = (about.dwFileVersionMS, about.dwFileVersionLS);
    let is_one = about.dwSignature == 0xFEEF_04BD && !about.dwFileFlags.contains(VS_FF_PRERELEASE);
    is_one.then_some([(high >> 16) as u16, high as u16, (low >> 16) as u16])
}

#[cfg(test)]
#[path = "../tests/unit/programs.rs"]
mod tests;
