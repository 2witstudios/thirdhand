use super::*;

/// Any program can send its window messages. One that is closed would take the settings away until the next start.
#[test]
fn no_program_closes_it() {
    show();
    let window = HWND(OURS.load(Ordering::SeqCst));
    let mut m = MSG::default();
    // SAFETY: the window is this thread's, and the message lives here.
    unsafe {
        for (message, w) in [(WM_CLOSE, 0), (WM_SYSCOMMAND, SC_CLOSE as usize)] {
            PostMessageW(Some(window), message, WPARAM(w), LPARAM(0)).unwrap();
        }
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
        assert!(IsWindow(Some(window)).as_bool() && press());
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() && !meant(&m) {}
        assert!(meant(&m));
    }
    hide();
}
