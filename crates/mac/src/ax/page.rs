//! What tells whose a part of a page is, where the page around it doesn't say so.

use std::ptr::{NonNull, null};

use engine::hands::Moment;
use objc2_application_services::AXTextMarker;
use objc2_core_foundation::{CFArray, CFRetained, CFString};

use super::{El, Lost, Value};

impl Value {
    /// The place in a text that this stands for, as the app writes it down. Nothing if it is none.
    pub(crate) fn mark(&self) -> Vec<u8> {
        let Some(mark) = self.0.as_ref().and_then(|v| v.downcast_ref::<AXTextMarker>()) else {
            return Vec::new();
        };
        // SAFETY: it only says how long it is.
        let long = usize::try_from(unsafe { mark.length() }).unwrap_or_default();
        if long == 0 {
            return Vec::new();
        }
        // SAFETY: it has that many bytes, for as long as it lives, and they are copied.
        unsafe { std::slice::from_raw_parts(mark.byte_ptr().as_ptr(), long).to_vec() }
    }
}

impl El {
    /// The names of what it says of itself.
    pub(crate) fn names(&self, until: Moment) -> Result<Vec<String>, Lost> {
        let _probe = crate::clock::Probe::of("names");
        self.hurry(until)?;
        let mut out: *const CFArray = null();
        // SAFETY: `out` is ours to write to, and what it is given belongs to us: an array of names.
        let (error, names) = unsafe {
            let e = self.0.copy_attribute_names(NonNull::from(&mut out));
            let names = NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p));
            (e, names.map(|n| CFRetained::cast_unchecked::<CFArray<CFString>>(n)))
        };
        Self::answer(error, until)?;
        Ok(names.ok_or(Lost::Unclear)?.iter().map(|n| n.to_string()).collect())
    }
}
