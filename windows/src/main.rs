mod ask;
mod guard;
mod host;
mod mcp;
mod pipe;
mod session;
mod sys;
mod timing;
mod uia;

use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const HELP: &str = "thirdhand: lets agents use this computer's apps in the background, over MCP.

  thirdhand mcp       the MCP server, for an agent's MCP settings
  thirdhand setup     says whether anything is needed (on Windows, nothing is)
  thirdhand status    stop state and stop key
  thirdhand stop      refuse everything until resumed (also ctrl+alt+escape)
  thirdhand resume    asks you on screen first
  thirdhand quit

  claude mcp add thirdhand -- thirdhand.exe mcp";

fn die(s: &str) -> ! { eprintln!("thirdhand: {s}"); std::process::exit(1) }

extern "system" fn keys(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        // Only that a key or button was pressed and when. Of the keys only whether it is one that switches windows.
        let (mut r, mut n) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
        let got = unsafe { GetRawInputData(HRAWINPUT(lp.0 as _), RID_INPUT, Some(&raw mut r as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
        if got != u32::MAX && r.header.dwType == RIM_TYPEKEYBOARD.0 { let k = unsafe { r.data.keyboard }; sys::key_seen(k.ExtraInformation, [VK_MENU.0, VK_LWIN.0, VK_RWIN.0].contains(&k.VKey)) }
        // 1: the left button went down.
        if got != u32::MAX && r.header.dwType == RIM_TYPEMOUSE.0 && unsafe { r.data.mouse.Anonymous.Anonymous.usButtonFlags } & 1 != 0 { sys::click_seen() }
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

fn serve(refuse_all: bool) -> ! {
    // Outside the person's desktop session there is nothing to see.
    let mut session = 0;
    let _ = unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut session) };
    if session == 0 { die("this isn't the person's desktop session; start `thirdhand serve` there") }
    let _ = std::fs::create_dir_all(host::home());
    uia::uia();
    let host = host::Host::new(refuse_all);
    let h = host.clone();
    std::thread::spawn(move || {
        let r = pipe::listen(|p| { let h = h.clone(); std::thread::spawn(move || mcp::Connection::serve(p, h)); });
        // Another one already serves.
        std::process::exit(if r.is_err() { 0 } else { 1 })
    });
    unsafe {
        let me = GetModuleHandleW(None).unwrap().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(keys), hInstance: me, lpszClassName: w!("thirdhand"), ..Default::default() });
        let win = CreateWindowExW(WINDOW_EX_STYLE(0), w!("thirdhand"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me), None).unwrap();
        let _ = RegisterRawInputDevices(&[6, 2].map(|usage| RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: RIDEV_INPUTSINK, hwndTarget: win }), size_of::<RAWINPUTDEVICE>() as u32);
        for (name, mods, key) in [("ctrl+alt+escape", MOD_CONTROL | MOD_ALT, VK_ESCAPE), ("ctrl+alt+shift+escape", MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_ESCAPE), ("ctrl+alt+pause", MOD_CONTROL | MOD_ALT, VK_PAUSE)] {
            if RegisterHotKey(None, 1, mods | MOD_NOREPEAT, key.0 as u32).is_ok() { let _ = host.stop_key.set(name); break }
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_HOTKEY { host::stop(); let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONHAND); }
            DispatchMessageW(&m);
        }
    }
    sys::end()
}

/// Start the background process so that it outlives whoever called.
fn start() {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().unwrap_or_else(|_| die("can't find itself"));
    // No window, its own group, and out of the caller's job if that is allowed: ending the caller's job would end it too.
    for flags in [0x0800_0000 | 0x200 | 0x0100_0000, 0x0800_0000 | 0x200] {
        let nul = std::process::Stdio::null;
        if std::process::Command::new(&exe).arg("serve").current_dir(std::env::temp_dir()).stdin(nul()).stdout(nul()).stderr(nul()).creation_flags(flags).spawn().is_ok() { return }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().map(String::as_str).unwrap_or("");
    if first == "serve" { serve(args.iter().any(|a| a == "--refuse-all")) }
    if args.len() != 1 || !["mcp", "setup", "status", "stop", "resume", "quit"].contains(&first) {
        println!("{HELP}");
        std::process::exit(if first.is_empty() || first.ends_with("help") { 0 } else { 1 })
    }
    let mut link = pipe::connect();
    if link.is_none() {
        if first == "quit" { return }
        start();
        for _ in 0..200 { std::thread::sleep(Duration::from_millis(25)); link = pipe::connect(); if link.is_some() { break } }
    }
    let Some(link) = link else { die("its background process didn't start") };
    if first == "mcp" {
        // The background process speaks MCP itself; this only joins it to the agent's stdin and stdout.
        let link = Arc::new(link);
        let up = link.clone();
        std::thread::spawn(move || {
            let (mut b, mut i) = (vec![0; 65536], std::io::stdin().lock());
            while let Ok(n) = i.read(&mut b) { if n == 0 || !up.write(&b[..n]) { break } }
            std::process::exit(0) // a pipe can't be half closed: the agent leaving ends the connection
        });
        let (mut b, mut o) = (vec![0; 65536], std::io::stdout().lock());
        while let Some(n) = link.read(&mut b) { if o.write_all(&b[..n]).and_then(|_| o.flush()).is_err() { break } }
        std::process::exit(0)
    }
    link.write(format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"thirdhand/{first}\"}}\n").as_bytes());
    link.lines(|l| {
        let m: serde_json::Value = serde_json::from_slice(l).unwrap_or_default();
        if let Some(t) = m["result"]["text"].as_str() { println!("{t}"); std::process::exit(0) }
        die(m["error"]["message"].as_str().unwrap_or("no answer"))
    });
    die("no answer")
}
