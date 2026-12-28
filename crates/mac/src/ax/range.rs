//! Where the cursor is in a text, or what is chosen there: from which character on, and how many.

use std::ptr::NonNull;

use engine::hands::Moment;
use objc2_application_services::{AXValue, AXValueType};
use objc2_core_foundation::CFRange;

use super::{El, Lost};

const NAME: &str = "AXSelectedTextRange";

/// The first character, and how many are chosen. None are where the cursor only stands.
pub(crate) type Range = (isize, isize);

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
}
