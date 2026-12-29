//! Which apps run, what they really are, and starting one behind the others.

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use engine::hands::{App, Kind, Ticket};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance};
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result, w};

use crate::start_menu::{Entry, entries};
use crate::{No, desk, ears, front, kinds};

/// What a program is, by its file and package: titles and names can lie.
#[derive(Clone, Default, Debug)]
pub(crate) struct Identity {
    pub(crate) path: Option<PathBuf>,
    /// The name it was built with, in lower case.
    pub(crate) original: String,
    /// A Store app's name in the system, in lower case.
    pub(crate) package: String,
}

impl Identity {
    fn of(path: Option<PathBuf>, package: &str) -> Identity {
        let original = path.as_deref().map(|p| version_text(p, "OriginalFilename")).unwrap_or_default();
        let original = original.to_lowercase().trim_end_matches(".mui").to_owned();
        Identity { path, original, package: package.to_lowercase() }
    }

    /// Its file's name in lower case, without `.exe`.
    pub(crate) fn stem(&self) -> &'static str {
        // Few apps run, and each name is kept once.
        static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
        let name = self.path.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().to_lowercase());
        let name = name.unwrap_or_default();
        let name = name.trim_end_matches(".exe");
        let mut names = crate::lock(&NAMES);
        if let Some(known) = names.iter().find(|n| **n == name) {
            return known;
        }
        let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
        names.push(kept);
        kept
    }

    fn app(&self, name: String, key: String, pid: Option<u32>) -> App {
        // The system lets nobody write where Store apps are.
        let installed = !self.package.is_empty() || self.path.as_deref().is_some_and(kinds::installed);
        App {
            run: pid.unwrap_or(0).into(),
            name,
            key,
            kind: kinds::of(self),
            running: pid.is_some(),
            installed,
        }
    }
}

/// A path as people write it.
pub(crate) fn plain(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().trim_start_matches(r"\\?\"))
}

fn process<T>(pid: u32, f: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    // SAFETY: the handle is closed here and used by nobody after.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let out = f(h);
        let _ = CloseHandle(h);
        out
    }
}

/// The program a process runs.
pub(crate) fn image(pid: u32) -> Option<PathBuf> {
    process(pid, |h| {
        let (mut b, mut n) = ([0u16; 2048], 2048);
        // SAFETY: the buffer is passed with its length.
        unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) }.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&b[..n as usize])))
    })
}

/// Whether the program is one of these.
pub(crate) fn runs(pid: u32, programs: &[&str]) -> bool {
    programs.contains(&Identity { path: image(pid), ..Identity::default() }.stem())
}

/// A Store app's name in the system, nothing for others.
fn package(pid: u32) -> String {
    let name = process(pid, |h| {
        let (mut b, mut n) = ([0u16; 512], 512);
        // SAFETY: the buffer is passed with its length.
        let got = unsafe { GetApplicationUserModelId(h, &mut n, Some(PWSTR(b.as_mut_ptr()))) };
        got.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]))
    });
    name.unwrap_or_default()
}

/// Text from a program's version block, such as `FileDescription`.
fn version_text(exe: &Path, what: &str) -> String {
    let path = HSTRING::from(exe.as_os_str());
    // SAFETY: what is read lies in the buffer, which outlives it, and its length is checked.
    unsafe {
        let n = GetFileVersionInfoSizeW(&path, None);
        let mut b = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoW(&path, None, n, b.as_mut_ptr().cast()).is_err() {
            return String::new();
        }
        let (mut p, mut len) = (std::ptr::null_mut::<c_void>(), 0);
        let found = VerQueryValueW(b.as_ptr().cast(), w!(r"\VarFileInfo\Translation"), &mut p, &mut len);
        if !found.as_bool() || len < 4 {
            return String::new();
        }
        let (lang, page) = (*p.cast::<u16>(), *p.cast::<u16>().add(1));
        let key = HSTRING::from(format!(r"\StringFileInfo\{lang:04x}{page:04x}\{what}"));
        if !VerQueryValueW(b.as_ptr().cast(), &key, &mut p, &mut len).as_bool() || len == 0 {
            return String::new();
        }
        PCWSTR(p.cast::<u16>()).to_string().unwrap_or_default().trim().to_owned()
    }
}

pub(crate) fn windows_folder() -> PathBuf {
    let mut b = [0u16; 300];
    // SAFETY: the buffer is passed with its length.
    let n = unsafe { GetWindowsDirectoryW(Some(&mut b)) } as usize;
    PathBuf::from(String::from_utf16_lossy(&b[..n.min(300)]))
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(h: HANDLE, class: i32, out: *mut c_void, len: u32, got: *mut u32) -> i32;
}

/// The existing files a process was started with.
pub(crate) fn files_named(pid: u32) -> Vec<PathBuf> {
    let files = process(pid, |h| {
        let mut b = vec![0u64; 9000];
        let mut n = 0;
        // SAFETY: 60 is the command line: its length in bytes, and where in the buffer its text begins.
        unsafe {
            if NtQueryInformationProcess(h, 60, b.as_mut_ptr().cast(), 72_000, &mut n) < 0 {
                return None;
            }
            let (bytes, text) = (*b.as_ptr().cast::<u16>(), *b.as_ptr().add(1).cast::<*const u16>());
            let mut line = std::slice::from_raw_parts(text, usize::from(bytes) / 2).to_vec();
            line.push(0);
            let mut count = 0;
            let argv = CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut count);
            if argv.is_null() {
                return None;
            }
            let all =
                (1..count.max(1) as usize).filter_map(|i| (*argv.add(i)).to_string().ok()).map(PathBuf::from);
            let files = all.filter(|p| p.is_absolute() && p.is_file()).collect();
            LocalFree(Some(HLOCAL(argv.cast())));
            Some(files)
        }
    });
    files.unwrap_or_default()
}

pub(crate) fn shows_folders(pid: u32) -> bool {
    runs(pid, &["explorer"])
}

/// The apps with a window that has a title, the topmost first.
fn known() -> Vec<(App, Identity)> {
    let mut out: Vec<(App, Identity)> = Vec::new();
    for w in desk::windows() {
        if out.iter().any(|(a, _)| a.run == u64::from(w.pid)) || desk::title(w.handle).is_empty() {
            continue;
        }
        let id = Identity::of(image(w.pid), &package(w.pid));
        let name = if id.package.is_empty() {
            id.path.as_deref().map(|p| version_text(p, "FileDescription"))
        } else {
            entries().iter().find(|e| e.id.eq_ignore_ascii_case(&id.package)).map(|e| e.name.clone())
        };
        let file = || id.path.as_deref().and_then(Path::file_stem).map(|s| s.to_string_lossy().into_owned());
        let name = name.filter(|n| !n.is_empty()).or_else(file).unwrap_or_default();
        let key = id.path.as_deref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let key = if id.package.is_empty() { key } else { id.package.clone() };
        let mut app = id.app(name, key, Some(w.pid));
        if w.pid == std::process::id() {
            // Our own window asks the person, whatever this program's file is called.
            app.kind = Kind::OffLimits;
        }
        out.push((app, id));
    }
    out
}

pub(crate) fn running() -> Vec<App> {
    known().into_iter().map(|(a, _)| a).collect()
}

/// By its name, its file's name with or without `.exe`, its path, its name in the system, or its
/// process, since two copies share all the others.
pub(crate) fn find(name: &str) -> Option<App> {
    let want = name.trim().to_lowercase();
    let is = |(app, id): &(App, Identity)| {
        let stem = id.stem();
        want.parse::<u64>().is_ok_and(|pid| pid == app.run)
            || app.name.to_lowercase() == want
            || app.key.to_lowercase() == want
            || !stem.is_empty() && (stem == want || want.strip_suffix(".exe") == Some(stem))
            || want == "file explorer" && stem == "explorer"
    };
    known().into_iter().find(is).map(|(app, _)| app).or_else(|| on_disk(name.trim(), &want))
}

fn file_name(target: &str) -> String {
    Path::new(target).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// An app that isn't running: from the Start menu, by its path, or one of Windows' own.
fn on_disk(name: &str, want: &str) -> Option<App> {
    let exe = if want.ends_with(".exe") { want.to_owned() } else { format!("{want}.exe") };
    let named = |e: &&Entry| e.name.to_lowercase() == want || e.id.to_lowercase() == want;
    let all = entries();
    if let Some(e) = all.iter().find(named).or_else(|| all.iter().find(|e| file_name(&e.target) == exe)) {
        return Some(from_menu(e));
    }
    let given = PathBuf::from(name);
    let program = |p: PathBuf| {
        let real = std::fs::canonicalize(&p).map(|r| plain(&r)).unwrap_or(p);
        let id = Identity::of(Some(real.clone()), "");
        let name = real.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        id.app(name, real.to_string_lossy().into_owned(), None)
    };
    if given.is_absolute() && want.ends_with(".exe") && given.is_file() {
        return Some(program(given));
    }
    if want.is_empty() || want.contains(['\\', '/', ':']) {
        return None;
    }
    let folders = [windows_folder().join("System32"), windows_folder()];
    folders.iter().map(|f| f.join(&exe)).find(|p| p.is_file()).map(program)
}

fn from_menu(e: &Entry) -> App {
    if e.id == "Microsoft.Windows.Explorer" {
        let path = windows_folder().join("explorer.exe");
        let key = path.to_string_lossy().into_owned();
        return Identity::of(Some(path), "").app(e.name.clone(), key, None);
    }
    if e.target.is_empty() && e.id.contains('!') {
        // Every program the package could start has to be all right.
        let manifest =
            std::fs::read_to_string(Path::new(&e.folder).join("AppxManifest.xml")).unwrap_or_default();
        let programs = manifest.split("Executable=\"").skip(1).filter_map(|s| s.split('"').next());
        let ids: Vec<Identity> =
            programs.map(|p| Identity::of(Some(Path::new(&e.folder).join(p)), &e.id)).collect();
        let bad = ids.iter().find(|i| kinds::of(i) == Kind::OffLimits).or(ids.first());
        let none = Identity { package: e.id.to_lowercase(), ..Identity::default() };
        return bad.unwrap_or(&none).app(e.name.clone(), e.id.clone(), None);
    }
    let program = file_name(&e.target).ends_with(".exe");
    let id = Identity::of(program.then(|| PathBuf::from(&e.target)), "");
    let mut app = id.app(e.name.clone(), e.target.clone(), None);
    // The Control Panel and its like have no program of their own, and options can make a program
    // another one.
    if !program || !e.args.is_empty() {
        app.kind = Kind::OffLimits;
    }
    app
}

/// Starts an app, or opens a file in it, behind whatever is in front.
pub(crate) fn start(app: &App, file: Option<&str>, ticket: Ticket) -> std::result::Result<u32, No> {
    if file.is_some_and(|f| !Path::new(f).is_absolute() || !Path::new(f).exists()) {
        return Err(No::Cannot("there is no such file"));
    }
    let (theirs, since) = (desk::front(), ears::tick());
    let done = if app.key.contains('!') && !app.key.contains('\\') {
        start_package(&app.key, file)
    } else if app.key.is_empty() {
        return Err(No::Cannot("it can't be told where it is"));
    } else {
        start_program(Path::new(&app.key), file)
    };
    let pid = done.map_err(|_| No::Cannot("Windows didn't start it; it may need an administrator"))?;
    front::opened(pid, theirs, since, ticket);
    Ok(pid)
}

fn start_program(exe: &Path, file: Option<&str>) -> Result<u32> {
    let file = file.map(|f| format!(" \"{f}\"")).unwrap_or_default();
    let line = format!("\"{}\"{file}", exe.display());
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let how = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: SW_SHOWNOACTIVATE.0 as u16,
        ..Default::default()
    };
    let mut started = PROCESS_INFORMATION::default();
    let home = HSTRING::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    // SAFETY: the command line can be written to and ends with a zero, and both handles are closed here.
    unsafe {
        let (exe, line) = (HSTRING::from(exe.as_os_str()), Some(PWSTR(line.as_mut_ptr())));
        let none = PROCESS_CREATION_FLAGS(0);
        CreateProcessW(&exe, line, None, None, false, none, None, &home, &how, &mut started)?;
        CloseHandle(started.hProcess)?;
        CloseHandle(started.hThread)?;
        Ok(started.dwProcessId)
    }
}

fn start_package(id: &str, file: Option<&str>) -> Result<u32> {
    let id = HSTRING::from(id);
    // SAFETY: ordinary calls on interfaces that live until the end of the block.
    unsafe {
        let system: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        let Some(file) = file else { return system.ActivateApplication(&id, None, AO_NONE) };
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None)?;
        let list: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
        let opened = system.ActivateForFile(&id, &list, w!("open"));
        // Not every app takes files that way. Most take a path.
        let path = HSTRING::from(format!("\"{file}\""));
        opened.or_else(|_| system.ActivateApplication(&id, &path, AO_NONE))
    }
}
