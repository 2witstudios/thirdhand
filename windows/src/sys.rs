//! Windows itself: which apps run and what they really are, opening them, the foreground, and keys.
use crate::mcp::{Fail, Res, fail};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_TRANSITIONS_FORCEDISABLED, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::{GetTickCount64, GetWindowsDirectoryW};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, PWSTR, w};

// MARK: processes

pub fn process<T>(pid: u32, f: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let r = f(h);
        CloseHandle(h).ok();
        r
    }
}
pub fn image(pid: u32) -> Option<PathBuf> {
    process(pid, |h| unsafe {
        let (mut b, mut n) = ([0u16; 2048], 2048);
        QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&b[..n as usize])))
    })
}
/// A Store app's ID, "" for other apps.
fn package(pid: u32) -> String {
    process(pid, |h| unsafe {
        let (mut b, mut n) = ([0u16; 512], 512);
        GetApplicationUserModelId(h, &mut n, Some(PWSTR(b.as_mut_ptr()))).is_ok().then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    }).unwrap_or_default()
}

#[link(name = "ntdll")]
unsafe extern "system" { fn NtQueryInformationProcess(h: HANDLE, class: i32, out: *mut c_void, len: u32, got: *mut u32) -> i32; }

/// Existing files named on an app's command line.
pub fn argument_files(pid: u32) -> Vec<PathBuf> {
    process(pid, |h| unsafe {
        let mut b = vec![0u64; 9000];
        let mut n = 0;
        // 60: the command line, as a UNICODE_STRING followed by its text.
        if NtQueryInformationProcess(h, 60, b.as_mut_ptr() as _, 72000, &mut n) < 0 { return None }
        let (len, at) = (*(b.as_ptr() as *const u16) as usize / 2, *(b.as_ptr().add(1) as *const *const u16));
        let mut line = std::slice::from_raw_parts(at, len).to_vec();
        line.push(0);
        let mut count = 0;
        let argv = CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut count);
        if argv.is_null() { return None }
        let files = (1..count as usize).filter_map(|i| (*argv.add(i)).to_string().ok()).map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file()).collect();
        LocalFree(Some(HLOCAL(argv as _)));
        Some(files)
    }).unwrap_or_default()
}

/// Text from an exe's version block, such as FileDescription.
fn version_text(exe: &Path, what: &str) -> String {
    unsafe {
        let path = HSTRING::from(exe.as_os_str());
        let n = GetFileVersionInfoSizeW(&path, None);
        let mut b = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoW(&path, None, n, b.as_mut_ptr() as _).is_err() { return String::new() }
        let (mut p, mut len) = (std::ptr::null_mut::<c_void>(), 0);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut p, &mut len).as_bool() || len < 4 { return String::new() }
        let (lang, page) = (*(p as *const u16), *(p as *const u16).add(1));
        let key = HSTRING::from(format!(r"\StringFileInfo\{lang:04x}{page:04x}\{what}"));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut p, &mut len).as_bool() || len == 0 { return String::new() }
        PCWSTR(p as *const u16).to_string().unwrap_or_default().trim().to_owned()
    }
}

pub fn windows_dir() -> PathBuf {
    let mut b = [0u16; 300];
    let n = unsafe { GetWindowsDirectoryW(Some(&mut b)) } as usize;
    PathBuf::from(String::from_utf16_lossy(&b[..n]))
}

/// What a program is, by its file and package: titles and names can lie.
#[derive(Clone, Default, Debug)]
pub struct Identity { pub path: Option<PathBuf>, pub exe: String, pub original: String, pub package: String }
impl Identity {
    pub fn of(path: Option<PathBuf>, package: String) -> Identity {
        let exe = path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let original = path.as_ref().map(|p| version_text(p, "OriginalFilename").to_lowercase().trim_end_matches(".mui").to_owned()).unwrap_or_default();
        Identity { path, exe, original, package: package.to_lowercase() }
    }
}

// MARK: windows

#[derive(Clone, Debug)]
pub struct Win { pub hwnd: isize, pub pid: u32, pub class: String }
pub fn hwnd(h: isize) -> HWND { HWND(h as _) }
pub fn class(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 1024];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}
fn pid(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)) }; p }

extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) }; true.into() }

/// The app a window belongs to. One host process draws the frame of every Store app; the app is inside it.
fn owner(h: HWND) -> u32 {
    let p = pid(h);
    if class(h) != "ApplicationFrameWindow" { return p }
    let mut kids: Vec<HWND> = vec![];
    unsafe { let _ = EnumChildWindows(Some(h), Some(collect), LPARAM(&raw mut kids as isize)); }
    kids.into_iter().find(|k| class(*k) == "Windows.UI.Core.CoreWindow" && pid(*k) != p).map(pid).unwrap_or(p)
}

/// Visible top-level windows, topmost first, without the desktop, taskbar and tooltips.
pub fn windows() -> Vec<Win> {
    let mut all: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(collect), LPARAM(&raw mut all as isize)); }
    all.into_iter().filter(|h| unsafe {
        let mut cloak = 0u32;
        let _ = DwmGetWindowAttribute(*h, DWMWA_CLOAKED, &raw mut cloak as _, 4);
        IsWindowVisible(*h).as_bool() && cloak == 0
    }).map(|h| Win { hwnd: h.0 as isize, pid: owner(h), class: class(h) })
        .filter(|w| !["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "tooltips_class32", "IME", "MSCTFIME UI"].contains(&w.class.as_str())).collect()
}

/// Explorer's windows that show a real folder. Its other windows are Control Panel pages, the Run dialog and such.
pub fn folders() -> Vec<isize> {
    fn all() -> windows::core::Result<Vec<isize>> {
        unsafe {
            let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let (mut real, mut other) = (vec![], vec![]);
            for i in 0..shell.Count()? {
                let Ok(d) = shell.Item(&i.into()) else { continue };
                let Ok(b) = d.cast::<IWebBrowser2>() else { continue };
                let h = b.HWND()?.0;
                // A window counts only if every tab in it is a folder.
                if b.LocationURL().unwrap_or_default().to_string().starts_with("file:///") { real.push(h) } else { other.push(h) }
            }
            real.retain(|h| !other.contains(h));
            Ok(real)
        }
    }
    all().unwrap_or_default()
}

// MARK: apps

#[derive(Clone, Debug)]
pub struct App { pub pid: u32, pub name: String, pub id: Identity, pub windows: Vec<Win> }

impl App {
    fn answers(&self, want: &str) -> bool {
        // Two copies of an app share a name; the list gives their process numbers.
        if let Ok(pid) = want.parse::<u32>() { return self.pid == pid }
        let stem = self.id.exe.trim_end_matches(".exe");
        self.name.to_lowercase() == want || self.id.exe == want || stem == want || (!self.id.package.is_empty() && self.id.package == want)
            || self.id.path.as_ref().is_some_and(|p| p.to_string_lossy().to_lowercase() == want) || (want == "file explorer" && stem == "explorer")
    }
    pub fn windows_now(&self) -> Vec<Win> {
        let folders = if self.id.exe == "explorer.exe" { Some(folders()) } else { None };
        windows().into_iter().filter(|w| w.pid == self.pid && folders.as_ref().is_none_or(|f| f.contains(&w.hwnd))).collect()
    }
    pub fn in_front(&self) -> bool { owner(unsafe { GetForegroundWindow() }) == self.pid }
}

/// Apps with a window that has a title, topmost first.
pub fn apps() -> Vec<App> {
    let mut out: Vec<App> = vec![];
    for w in windows() {
        if let Some(a) = out.iter_mut().find(|a| a.pid == w.pid) { a.windows.push(w); continue }
        if title(w.hwnd).is_empty() { continue }
        let id = Identity::of(image(w.pid), package(w.pid));
        let name = if id.package.is_empty() { id.path.as_ref().map(|p| version_text(p, "FileDescription")).unwrap_or_default() }
            else { entries().iter().find(|e| e.id.eq_ignore_ascii_case(&id.package)).map(|e| e.name.clone()).unwrap_or_default() };
        let name = if name.is_empty() { id.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or("?".into()) } else { name };
        out.push(App { pid: w.pid, name, id, windows: vec![w] });
    }
    out
}
pub fn find(name: &str) -> Option<App> {
    let want = name.to_lowercase();
    apps().into_iter().find(|a| a.answers(&want))
}

/// The Start menu's apps.
struct Entry { name: String, id: String, target: String, args: String, folder: String }
fn entries() -> &'static [Entry] {
    static ALL: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| read_entries().unwrap_or_default())
}
fn read_entries() -> windows::core::Result<Vec<Entry>> {
    let key = |g: u128, pid| PROPERTYKEY { fmtid: GUID::from_u128(g), pid };
    let (target, args) = (key(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25, 2), key(0x436F2667_14E2_4FEB_B30A_146C53B5B674, 100));
    let folder = key(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3, 15);
    unsafe {
        let all: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let each: IEnumShellItems = all.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut one = [None];
            if each.Next(&mut one, None).is_err() { break }
            let Some(it) = one[0].take() else { break };
            let it: IShellItem2 = it.cast()?;
            let text = |k: &PROPERTYKEY| it.GetString(k).ok().map(|s| { let t = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as _)); t }).unwrap_or_default();
            let name = it.GetDisplayName(SIGDN_NORMALDISPLAY)?;
            out.push(Entry { name: name.to_string().unwrap_or_default(), id: text(&PKEY_AppUserModel_ID), target: text(&target), args: text(&args), folder: text(&folder) });
            CoTaskMemFree(Some(name.0 as _));
        }
        Ok(out)
    }
}

pub enum Launch { Program(PathBuf), Package { id: String, folder: PathBuf } }
impl Launch {
    /// Every program this could start.
    pub fn identities(&self) -> Vec<Identity> {
        match self {
            Launch::Program(p) => vec![Identity::of(Some(p.clone()), String::new())],
            Launch::Package { id, folder } => {
                let text = std::fs::read_to_string(folder.join("AppxManifest.xml")).unwrap_or_default();
                let exes: Vec<_> = text.split("Executable=\"").skip(1).filter_map(|s| s.split('"').next()).map(|e| Identity::of(Some(folder.join(e)), id.clone())).collect();
                if exes.is_empty() { vec![Identity { package: id.to_lowercase(), ..Default::default() }] } else { exes }
            }
        }
    }
}

/// What `name` would start: a Start menu app, or a program's path.
pub fn resolve(name: &str) -> Res<Launch> {
    let want = name.to_lowercase();
    let stem = |t: &str| Path::new(t).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let all = entries();
    if let Some(e) = all.iter().find(|e| e.name.to_lowercase() == want || e.id.to_lowercase() == want)
        .or_else(|| all.iter().find(|e| { let s = stem(&e.target); !s.is_empty() && (s == want || s == format!("{want}.exe")) })) {
        if e.target.is_empty() && e.id.contains('!') { return Ok(Launch::Package { id: e.id.clone(), folder: e.folder.clone().into() }) }
        if e.id == "Microsoft.Windows.Explorer" { return Ok(Launch::Program(windows_dir().join("explorer.exe"))) }
        // Control Panel, Run and .msc consoles are entries without a program of their own.
        if stem(&e.target).ends_with(".exe") {
            if !e.args.is_empty() && !crate::guard::blocks(&Identity::of(Some(e.target.clone().into()), String::new())) { return fail(format!("{name} starts with extra options, so it won't be opened; ask the person to open it")) }
            return Ok(Launch::Program(e.target.clone().into()));
        }
        return fail(format!("{name} is off limits to agents"));
    }
    let p = PathBuf::from(name);
    if p.is_absolute() && want.ends_with(".exe") && p.is_file() { return Ok(Launch::Program(std::fs::canonicalize(&p).ok().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(p))) }
    for d in ["System32", ""] {
        let p = windows_dir().join(d).join(if want.ends_with(".exe") { want.clone() } else { format!("{want}.exe") });
        if !want.contains(['\\', '/']) && p.is_file() { return Ok(Launch::Program(p)) }
    }
    fail(format!("no app called \"{name}\""))
}

pub fn launch(what: &Launch, file: Option<&Path>) -> Res<()> {
    unsafe {
        match what {
            Launch::Program(exe) => {
                let mut line: Vec<u16> = format!("\"{}\"{}", exe.display(), file.map(|f| format!(" \"{}\"", f.display())).unwrap_or_default()).encode_utf16().chain([0]).collect();
                let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, dwFlags: STARTF_USESHOWWINDOW, wShowWindow: SW_SHOWNOACTIVATE.0 as u16, ..Default::default() };
                let mut pi = PROCESS_INFORMATION::default();
                let home = std::env::var("USERPROFILE").unwrap_or_default();
                CreateProcessW(&HSTRING::from(exe.as_os_str()), Some(PWSTR(line.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, &HSTRING::from(home), &si, &mut pi)
                    .map_err(|e| Fail(if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() { "it runs only as administrator; ask the person to open it".into() } else { format!("couldn't open it: {}", e.message()) }))?;
                CloseHandle(pi.hProcess).ok();
                CloseHandle(pi.hThread).ok();
            }
            Launch::Package { id, .. } => {
                let go = || -> windows::core::Result<u32> {
                    let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
                    let id = HSTRING::from(id);
                    match file {
                        None => m.ActivateApplication(&id, None, AO_NONE),
                        Some(f) => {
                            let it: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(f.as_os_str()), None)?;
                            let list: IShellItemArray = SHCreateShellItemArrayFromShellItem(&it)?;
                            m.ActivateForFile(&id, &list, w!("open"))
                                // Not every app takes files that way; most take a path.
                                .or_else(|_| m.ActivateApplication(&id, &HSTRING::from(format!("\"{}\"", f.display())), AO_NONE))
                        }
                    }
                };
                go().map_err(|e| Fail(format!("couldn't open it: {}", e.message())))?;
            }
        }
    }
    Ok(())
}

// MARK: the foreground and the person's keys

/// Marks keys sent from here, so they don't count as the person's.
const OURS: usize = 0x3368_6E64;
static TYPED: AtomicU64 = AtomicU64::new(0);
/// When the person last clicked or pressed Alt or the Windows key: that may have been them choosing a window.
static SWITCHED: AtomicU64 = AtomicU64::new(0);
pub fn now() -> u64 { unsafe { GetTickCount64() } }
pub fn key_seen(extra: u32, switches: bool) {
    if extra as usize == OURS { return }
    TYPED.store(now(), SeqCst);
    if switches { SWITCHED.store(now(), SeqCst) }
}
pub fn click_seen() { SWITCHED.store(now(), SeqCst) }
pub fn switched_since(t: u64) -> bool { SWITCHED.load(SeqCst) >= t }
/// Has the person pressed a key in the last 1.5 s, or do they hold one that would change ours?
pub fn typing() -> bool {
    unsafe {
        GetTickCount64() - TYPED.load(SeqCst) < 1500 || [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0)
    }
}

/// Windows lets only the foreground's own thread hand it on, so join that thread for the moment.
pub fn to_front(h: isize, patience: Duration) -> bool {
    unsafe {
        let h = hwnd(h);
        if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        let front = || GetForegroundWindow() == h;
        if front() { return true }
        let _ = SetForegroundWindow(h);
        if !front() {
            let (me, them) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
            let _ = AttachThreadInput(me, them, true);
            let _ = BringWindowToTop(h);
            let _ = SetForegroundWindow(h);
            let _ = AttachThreadInput(me, them, false);
        }
        let end = Instant::now() + patience;
        while !front() { if Instant::now() > end { return false } std::thread::sleep(Duration::from_millis(10)) }
        true
    }
}
/// While this lives, these windows don't come forward by themselves: a classic button takes the focus when it is pressed,
/// however it is pressed, and with it the foreground.
pub struct Quiet(Vec<isize>);
impl Quiet {
    pub fn new(all: &[Win]) -> Quiet {
        Quiet(all.iter().filter(|w| unsafe {
            let was = GetWindowLongPtrW(hwnd(w.hwnd), GWL_EXSTYLE);
            was & WS_EX_NOACTIVATE.0 as isize == 0 && SetWindowLongPtrW(hwnd(w.hwnd), GWL_EXSTYLE, was | WS_EX_NOACTIVATE.0 as isize) != 0
        }).map(|w| w.hwnd).collect())
    }
}
impl Drop for Quiet {
    fn drop(&mut self) { for h in &self.0 { unsafe { SetWindowLongPtrW(hwnd(*h), GWL_EXSTYLE, GetWindowLongPtrW(hwnd(*h), GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize)) }; } }
}

/// Ends this process at once. The ordinary way first cuts off the other threads, and hangs for good if one held a lock.
pub fn end() -> ! { unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); } std::process::exit(0) }

/// Chrome stops drawing a page whose window is completely covered, and then the page can't be read. It draws covered windows
/// while Windows shows its previews, so a preview of ours, one pixel off the screen, keeps pages readable and moves nothing
/// of the person's. It goes away when no page has been used for a while. True if `pid` has only now been told.
pub fn uncover(pid: u32) -> bool { preview(pid, false) }
pub fn uncover_again(pid: u32) { preview(pid, true); }
fn preview(pid: u32, again: bool) -> bool {
    struct Preview { window: isize, told: Vec<u32>, used: Instant }
    static ONE: Mutex<Option<Preview>> = Mutex::new(None);
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_TIMER {
            let mut p = ONE.lock().unwrap();
            if let Some(p) = p.as_mut() && !p.told.is_empty() && p.used.elapsed() > Duration::from_secs(45) { p.told.clear(); unsafe { let _ = ShowWindow(h, SW_HIDE); } }
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    static START: Once = Once::new();
    START.call_once(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            // Chrome goes by this name.
            let name = w!("TaskListThumbnailWnd");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: name, ..Default::default() });
            let h = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, name, None, WS_POPUP, -32000, -32000, 1, 1, None, None, None, None).map(|h| h.0 as isize).unwrap_or(0);
            let _ = tx.send(h);
            if h == 0 { return }
            SetTimer(Some(hwnd(h)), 1, 5000, None);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); }
        });
        let window = rx.recv().unwrap_or(0);
        *ONE.lock().unwrap() = Some(Preview { window, told: vec![], used: Instant::now() });
    });
    let mut p = ONE.lock().unwrap();
    let Some(p) = p.as_mut().filter(|p| p.window != 0) else { return false };
    p.used = Instant::now();
    if !again && p.told.contains(&pid) { return false }
    if !again { p.told.push(pid) }
    // A Chrome started since hasn't seen it come: show it anew. Not waited for, since the lock is held.
    unsafe { let _ = ShowWindowAsync(hwnd(p.window), SW_HIDE); let _ = ShowWindowAsync(hwnd(p.window), SW_SHOWNOACTIVATE); }
    true
}

/// A minimised window, put back behind all others, without taking the front. False if it wasn't minimised.
pub fn unfold(h: isize) -> bool {
    unsafe {
        if !IsIconic(hwnd(h)).as_bool() { return false }
        let still = |on: BOOL| { let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4); };
        still(true.into());
        let theirs = front_window();
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let _ = GetWindowPlacement(hwnd(h), &mut p);
        p.showCmd = SW_SHOWNOACTIVATE.0 as u32;
        let _ = SetWindowPlacement(hwnd(h), &p);
        // Chrome may still come forward as it is restored.
        let end = Instant::now() + Duration::from_millis(150);
        while Instant::now() < end { if front_window() == h { to_front(theirs, Duration::from_millis(300)); break } std::thread::sleep(Duration::from_millis(3)); }
        let _ = SetWindowPos(hwnd(h), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        still(false.into());
        true
    }
}

/// Typing into Chrome's window while another app is in front. The person's own typing goes to theirs.
pub struct Typist(pub isize);
impl Typist {
    pub fn erase(&self) {
        tell(self.0, WM_KEYDOWN, VK_BACK.0 as usize, 0x000E_0001);
        tell(self.0, WM_KEYUP, VK_BACK.0 as usize, 0xC00E_0001u32 as i32 as isize);
    }
    /// Text as typed. Shift goes with a new line: plain Return sends in many boxes.
    pub fn write(&self, text: &str) {
        for u in text.replace("\r\n", "\n").encode_utf16() {
            if u != 10 && u != 13 { tell(self.0, WM_CHAR, u as usize, 1); continue }
            unsafe {
                let (me, it) = (GetCurrentThreadId(), GetWindowThreadProcessId(hwnd(self.0), None));
                let joined = AttachThreadInput(me, it, true).as_bool();
                let mut was = [0u8; 256];
                let _ = GetKeyboardState(&mut was);
                let mut with = was;
                with[VK_SHIFT.0 as usize] = 0x80;
                with[VK_LSHIFT.0 as usize] = 0x80;
                let _ = SetKeyboardState(&with);
                tell(self.0, WM_KEYDOWN, VK_RETURN.0 as usize, 0x001C_0001);
                tell(self.0, WM_CHAR, 13, 0x001C_0001);
                tell(self.0, WM_KEYUP, VK_RETURN.0 as usize, 0xC01C_0001u32 as i32 as isize);
                let _ = SetKeyboardState(&was);
                if joined { let _ = AttachThreadInput(me, it, false); }
            }
        }
    }
}
fn tell(h: isize, m: u32, w: usize, l: isize) { unsafe { SendMessageTimeoutW(hwnd(h), m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 1000, None) }; }

/// Windows lets any app come forward once nobody has touched the keyboard or mouse for a while, 200 s unless changed. Chrome
/// does so when a control in its page gets the focus. A mouse move of no distance counts as a touch: nothing moves or is typed.
pub fn hold_front() {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut l) }.as_bool() && (now() as u32).wrapping_sub(l.dwTime) < 60_000 { return }
    let still = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, dwExtraInfo: OURS, ..Default::default() } } };
    unsafe { SendInput(&[still], size_of::<INPUT>() as i32) };
}

/// The app a window belongs to.
pub fn app_of(h: isize) -> u32 { owner(hwnd(h)) }
pub fn front_window() -> isize { unsafe { GetForegroundWindow() }.0 as isize }

pub struct Chord { pub ctrl: bool, pub shift: bool, pub alt: bool, pub key: u16, pub name: String }
impl Chord {
    pub fn plain(&self) -> bool { !self.ctrl && !self.shift && !self.alt }
    pub fn new(t: &str) -> Res<Chord> {
        let mut c = Chord { ctrl: false, shift: false, alt: false, key: 0, name: String::new() };
        for p in t.to_lowercase().split('+').map(str::trim) {
            match p {
                // A plan written for a Mac means Control here.
                "ctrl" | "control" | "cmd" | "command" | "strg" => c.ctrl = true,
                "shift" => c.shift = true,
                "alt" | "opt" | "option" => c.alt = true,
                "win" | "windows" | "super" | "meta" => return fail("the Windows key is off limits: it works Windows itself, not the app"),
                _ => {
                    c.key = match p {
                        "return" | "enter" => VK_RETURN.0, "tab" => VK_TAB.0, "space" => VK_SPACE.0, "delete" | "del" => VK_DELETE.0, "backspace" => VK_BACK.0,
                        "escape" | "esc" => VK_ESCAPE.0, "left" => VK_LEFT.0, "right" => VK_RIGHT.0, "up" => VK_UP.0, "down" => VK_DOWN.0,
                        "home" => VK_HOME.0, "end" => VK_END.0, "pageup" => VK_PRIOR.0, "pagedown" => VK_NEXT.0,
                        "=" => VK_OEM_PLUS.0, "-" => VK_OEM_MINUS.0, "," => VK_OEM_COMMA.0, "." => VK_OEM_PERIOD.0, "/" => VK_OEM_2.0,
                        _ if p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric() => p.to_uppercase().as_bytes()[0] as u16,
                        _ => match p.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) { Some(n @ 1..=12) => VK_F1.0 + n - 1, _ => return fail(format!("unknown key \"{p}\"")) },
                    };
                    c.name = p.into();
                }
            }
        }
        if c.key == 0 { return fail(format!("no key in \"{t}\"")) }
        Ok(c)
    }
    fn extended(&self) -> bool { [VK_DELETE, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT].iter().any(|k| k.0 == self.key) }

    /// To one window, in the background. The key state doesn't change, so it can't carry Ctrl, Shift or Alt.
    pub fn post(&self, to: isize) -> Res<()> {
        unsafe {
            let scan = MapVirtualKeyW(self.key as u32, MAPVK_VK_TO_VSC);
            let l = 1 | (scan & 0xff) << 16 | (self.extended() as u32) << 24;
            PostMessageW(Some(hwnd(to)), WM_KEYDOWN, WPARAM(self.key as usize), LPARAM(l as isize))
                .and_then(|_| PostMessageW(Some(hwnd(to)), WM_KEYUP, WPARAM(self.key as usize), LPARAM((l | 0xC000_0000) as i32 as isize)))
                .map_err(|e| Fail(format!("the key wasn't taken: {}", e.message())))
        }
    }
    /// To whatever is in front: the caller has just made sure it is the right app.
    pub fn send(&self) -> Res<()> {
        let one = |vk: u16, up: bool, ext: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT {
            wVk: VIRTUAL_KEY(vk), wScan: unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16,
            dwFlags: KEYBD_EVENT_FLAGS(if up { KEYEVENTF_KEYUP.0 } else { 0 } | if ext { KEYEVENTF_EXTENDEDKEY.0 } else { 0 }), time: 0, dwExtraInfo: OURS } } };
        let mods: Vec<u16> = [(self.ctrl, VK_CONTROL), (self.shift, VK_SHIFT), (self.alt, VK_MENU)].iter().filter(|m| m.0).map(|m| m.1.0).collect();
        let mut all: Vec<INPUT> = mods.iter().map(|m| one(*m, false, false)).collect();
        all.extend([one(self.key, false, self.extended()), one(self.key, true, self.extended())]);
        all.extend(mods.iter().rev().map(|m| one(*m, true, false)));
        if unsafe { SendInput(&all, size_of::<INPUT>() as i32) } as usize == all.len() { Ok(()) } else { fail("Windows blocked the keys") }
    }
}
