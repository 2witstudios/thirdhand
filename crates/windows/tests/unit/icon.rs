use super::*;

/// Any program can send its window messages. One that is closed would take the settings away until the next start. No icon is
/// put beside the clock here, and only this test's own window hears anything: thirdhand may run on this computer.
#[test]
fn no_program_closes_it() {
    let window = window().unwrap();
    let mut m = MSG::default();
    let close = [(WM_CLOSE, 0, 0), (WM_SYSCOMMAND, SC_CLOSE as usize, 0), (TOLD, 0, WM_LBUTTONUP as isize)];
    // SAFETY: the window is this thread's, and the message lives here.
    unsafe {
        for (message, w, l) in close {
            PostMessageW(Some(window), message, WPARAM(w), LPARAM(l)).unwrap();
        }
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() && m.message != MEANT {
            DispatchMessageW(&m);
        }
        assert!(IsWindow(Some(window)).as_bool() && m.message == MEANT);
        DestroyWindow(window).unwrap();
    }
}
