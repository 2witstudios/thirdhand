//! Asking about all that is in a window in one question.

use engine::hands::Moment;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};

use super::{El, Names, Value};
use crate::quirks;

/// What many things said, each with as many answers as there were questions.
pub(crate) struct Whole(pub(crate) Vec<(El, Vec<Value>)>);

// SAFETY: values that nobody changes, counted atomically, and given away as a whole.
unsafe impl Send for Whole {}

/// What an answer about many things is written with. Made once: it is looked for in every part of one.
struct Words {
    value: CFRetained<CFString>,
    count: CFRetained<CFString>,
    error: CFRetained<CFString>,
}

impl Words {
    fn new() -> Words {
        let [value, count, error] = ["value", "count", "error"].map(CFString::from_static_str);
        Words { value, count, error }
    }

    /// One thing's answer among those to a question about all of it: what it said, or why it couldn't, or neither.
    /// Nothing if it is a list that isn't all there.
    fn part(&self, of: &CFDictionary<CFType, CFType>, name: &CFString) -> Option<Value> {
        let Some(about) = of.get(name.as_ref()).and_then(|a| a.downcast::<CFDictionary>().ok()) else {
            return Some(Value(None));
        };
        // SAFETY: as in `quirks::whole`.
        let about: CFRetained<CFDictionary<CFType, CFType>> = unsafe { CFRetained::cast_unchecked(about) };
        let value = about.get(self.value.as_ref());
        if let Some(list) = value.as_ref().and_then(|v| v.downcast_ref::<CFArray>()) {
            let count = about.get(self.count.as_ref())?.downcast_ref::<CFNumber>()?.as_i64();
            if count != i64::try_from(list.len()).ok() {
                return None;
            }
        }
        Some(Value(value.or_else(|| about.get(self.error.as_ref()))))
    }
}

impl El {
    /// The same about it and all that is in it, in one question. Nothing where that can't be had: then each
    /// has to be asked.
    pub(crate) fn ask_whole(&self, names: &Names, until: Moment) -> Whole {
        let _probe = crate::clock::Probe::of("ask_whole");
        if self.hurry(until).is_err() {
            return Whole(Vec::new());
        }
        let Some(all) = quirks::whole(&self.0, names.0.as_opaque()) else {
            return Whole(Vec::new());
        };
        let (words, names) = (Words::new(), names.0.to_vec());
        let (els, said) = all.to_vecs();
        let each = els.into_iter().zip(said).filter_map(|(el, said)| {
            let el = El(el.downcast::<AXUIElement>().ok()?);
            // SAFETY: as in `quirks::whole`.
            let said = unsafe { CFRetained::cast_unchecked(said.downcast::<CFDictionary>().ok()?) };
            Some((el, names.iter().map(|n| words.part(&said, n)).collect::<Option<_>>()?))
        });
        Whole(each.collect())
    }
}
