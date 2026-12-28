//! Whether a program still runs.

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

/// A process that can be asked whether it still runs. While this is held its number isn't given to another.
pub(crate) struct Process(HANDLE);
// SAFETY: a process handle may be used from any thread.
unsafe impl Send for Process {}

impl Process {
    pub(crate) fn open(pid: u32) -> Option<Process> {
        // SAFETY: takes no pointers.
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok().map(Process)
    }
    pub(crate) fn over(&self) -> bool {
        // SAFETY: the handle is ours and open.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, and this is its last use.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
