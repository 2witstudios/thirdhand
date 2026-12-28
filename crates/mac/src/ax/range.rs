//! Where the cursor is in a text, or what is chosen there: from which character on, and how many.

use std::ptr::NonNull;

use engine::hands::Moment;
use objc2_application_services::{AXValue, AXValueType};
use objc2_core_foundation::{CFRange, CFRetained, CFType};

use super::{El, Lost};

const NAME: &str = "AXSelectedTextRange";
const MARKS: &str = "AXSelectedTextMarkerRange";

/// The first character, and how many are chosen. None are where the cursor only stands.
pub(crate) type Range = (isize, isize);

/// The same in a browser's own words, which only that browser can read.
pub(crate) struct Marks(CFRetained<CFType>);

// SAFETY: it is a value that never changes, and nothing is done with it but giving it back.
unsafe impl Send for Marks {}

impl El {
    /// Nothing if it doesn't say.
    pub(crate) fn range(&self, until: Moment) -> Option<Range> {
        let mut range = CFRange { location: 0, length: 0 };
        let value = self.get(NAME, until).ok()?;
        // SAFETY: the place is ours, and of the sort that is named.
        unsafe { value.write(AXValueType::CFRange, NonNull::from(&mut range).cast()) }
            .then_some((range.location, range.length))
    }

    pub(crate) fn set_range(&self, (location, length): Range, until: Moment) -> Result<(), Lost> {
        let mut range = CFRange { location, length };
        // SAFETY: it is copied, and of the sort that is named.
        let value = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&mut range).cast()) };
        let value = value.ok_or(Lost::Unclear)?;
        self.set(NAME, &value, until)
    }

    pub(crate) fn marks(&self, until: Moment) -> Option<Marks> {
        self.get(MARKS, until).ok()?.0.map(Marks)
    }

    pub(crate) fn set_marks(&self, marks: &Marks, until: Moment) -> Result<(), Lost> {
        self.set(MARKS, &marks.0, until)
    }
}
