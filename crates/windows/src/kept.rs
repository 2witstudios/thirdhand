//! What outlives the process: a few words of this account's, in its part of the registry. Every program of the person's can
//! write there, so nothing that is kept here holds against one that means harm.

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, w};

const PLACE: PCWSTR = w!(r"Software\thirdhand");

/// What is kept under this name.
pub fn read(name: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut long = size_of_val(&text) as u32;
    let into = Some(text.as_mut_ptr().cast());
    let name = HSTRING::from(name);
    // SAFETY: the buffer is passed with its length, and the names outlive the call.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, PLACE, &name, RRF_RT_REG_SZ, None, into, Some(&mut long)) }
        .ok()
        .ok()?;
    let end = text.iter().position(|c| *c == 0)?;
    String::from_utf16(&text[..end]).ok()
}

/// Keeps this under this name. False if it can't be kept.
pub fn write(name: &str, text: &str) -> bool {
    let (name, text) = (HSTRING::from(name), HSTRING::from(text));
    let long = (text.len() as u32 + 1) * 2;
    let from = Some(text.as_ptr().cast());
    // SAFETY: the text ends with a zero, which its length counts, and all of it outlives the call.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PLACE, &name, REG_SZ.0, from, long) }.is_ok()
}

/// Forgets it. False if it may still be there.
pub fn forget(name: &str) -> bool {
    // SAFETY: the names outlive the call.
    let done = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PLACE, &HSTRING::from(name)) };
    done.is_ok() || done == ERROR_FILE_NOT_FOUND
}

#[cfg(test)]
#[path = "../tests/unit/kept.rs"]
mod tests;
