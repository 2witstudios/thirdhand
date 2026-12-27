//! Throwaway: putting the windows of the app in front back without moving its keys.
use super::*;
use std::time::Duration;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

/// Its app raises it.
pub fn raise(id: u32, pid: u32) {
    let until = clock::now() + Duration::from_millis(500);
    let all = ax::El::app(pid as i32).get("AXWindows", until).map(|v| v.elements()).unwrap_or_default();
    match all.iter().find(|e| e.window() == Some(i64::from(id))) {
        Some(e) => { let _ = e.perform("AXRaise", until); }
        None => println!("       no window {id}"),
    }
}
/// Asks macOS to bring it forward with all its windows.
pub fn activate_all(pid: u32) {
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32) {
        println!("       said {}", app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows));
    }
}
