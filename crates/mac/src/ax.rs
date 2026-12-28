//! Asking an app through Accessibility. Each question goes to the app itself, so an app that hangs answers
//! none of them: every one is given only the time that is left.

use std::hash::{Hash, Hasher};
use std::ptr::{NonNull, null};
use std::time::Duration;

use engine::hands::Moment;
use objc2_application_services::{
    AXCopyMultipleAttributeOptions, AXError, AXObserver, AXUIElement, AXValue, AXValueType,
};
use objc2_core_foundation::{
    CFArray, CFAttributedString, CFBoolean, CFDictionary, CFEqual, CFHash, CFNumber, CFRetained, CFString,
    CFType, CFURL, CGPoint, CGSize,
};

use crate::{clock, quirks};

/// Why an app gave no answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lost {
    /// Not within the time there was.
    Late,
    /// What was asked about, or its app, isn't there any more.
    Gone,
    /// It has no such thing.
    Nothing,
    /// It couldn't say, for a reason of its own.
    Unclear,
    /// macOS doesn't let us use the app. It can say so after it said that we may (`docs/mac.md`).
    Refused,
}

/// Something in an app's window, as long as it lives. The same one is equal however often it is found.
#[derive(Clone, Debug)]
pub(crate) struct El(CFRetained<AXUIElement>);

// SAFETY: an AXUIElement is an immutable name for something in another process, counted atomically, and
// Accessibility's calls may come from any thread.
unsafe impl Send for El {}

impl PartialEq for El {
    fn eq(&self, other: &El) -> bool {
        CFEqual(Some(&self.0), Some(&other.0))
    }
}
impl Eq for El {}
impl Hash for El {
    fn hash<H: Hasher>(&self, h: &mut H) {
        h.write_usize(CFHash(Some(&self.0)));
    }
}

/// An answer to one of several questions asked at once.
pub(crate) struct Value(Option<CFRetained<CFType>>);

#[cfg(test)]
impl Value {
    /// These words, or no answer at all.
    pub(crate) fn of(words: Option<&str>) -> Value {
        Value(words.map(|w| CFString::from_str(w).into()))
    }

    /// The reason why there is none.
    pub(crate) fn why(mut error: AXError) -> Value {
        // SAFETY: an AXError is what a value of this type holds, and it is copied.
        let v = unsafe { AXValue::new(AXValueType::AXError, NonNull::from(&mut error).cast()) };
        Value(v.map(Into::into))
    }
}

impl Value {
    /// Words, or a number, an address or a yes or no written out.
    pub(crate) fn text(&self) -> String {
        let Some(v) = &self.0 else { return String::new() };
        if let Some(s) = v.downcast_ref::<CFString>() {
            s.to_string()
        } else if let Some(s) = v.downcast_ref::<CFAttributedString>() {
            s.string().map(|s| s.to_string()).unwrap_or_default()
        } else if let Some(b) = v.downcast_ref::<CFBoolean>() {
            if b.as_bool() { "1" } else { "0" }.to_owned()
        } else if let Some(n) = v.downcast_ref::<CFNumber>() {
            let whole = n.as_i64().filter(|_| !n.is_float_type()).map(|i| i.to_string());
            whole.or_else(|| n.as_f64().map(|f| f.to_string())).unwrap_or_default()
        } else if let Some(u) = v.downcast_ref::<CFURL>() {
            // One may be written as what comes after another.
            u.absolute_url().map(|u| u.string().to_string()).unwrap_or_default()
        } else {
            String::new()
        }
    }

    pub(crate) fn flag(&self) -> Option<bool> {
        self.0.as_ref()?.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
    }

    pub(crate) fn number(&self) -> Option<f64> {
        self.0.as_ref()?.downcast_ref::<CFNumber>()?.as_f64()
    }

    pub(crate) fn element(&self) -> Option<El> {
        self.0.clone()?.downcast::<AXUIElement>().ok().map(El)
    }

    pub(crate) fn elements(&self) -> Vec<El> {
        let Some(a) = self.0.as_ref().and_then(|v| v.downcast_ref::<CFArray>()) else { return Vec::new() };
        // SAFETY: Accessibility gives arrays of CF objects only, and each is looked at before it is used.
        let a: &CFArray<CFType> = unsafe { a.cast_unchecked() };
        a.iter().filter_map(|e| e.downcast::<AXUIElement>().ok()).map(El).collect()
    }

    /// Writes down a place or a size. False if it is none.
    ///
    /// # Safety
    ///
    /// `to` has to be of the sort that is named.
    unsafe fn write(&self, sort: AXValueType, to: NonNull<std::ffi::c_void>) -> bool {
        // SAFETY: it says no if it is of another sort, and the caller sees to the rest.
        self.0
            .as_ref()
            .and_then(|v| v.downcast_ref::<AXValue>())
            .is_some_and(|v| unsafe { v.value(sort, to) })
    }

    /// Whether there was no answer at all, not even why.
    pub(crate) fn missing(&self) -> bool {
        self.0.is_none()
    }

    /// Throwaway: which error this is, and of what sort it is otherwise.
    pub(crate) fn code(&self) -> String {
        let Some(v) = self.0.as_ref() else { return "nothing at all".into() };
        let Some(v) = v.downcast_ref::<AXValue>() else { return format!("words {:?}", self.text()) };
        let mut error = AXError::Success;
        // SAFETY: as in `unclear`.
        let is = unsafe {
            v.r#type() == AXValueType::AXError
                && v.value(AXValueType::AXError, NonNull::from(&mut error).cast())
        };
        if is { format!("error {}", error.0) } else { "another value".into() }
    }

    /// Whether the app couldn't say. That it has no such thing is an answer.
    pub(crate) fn unclear(&self) -> bool {
        let Some(v) = self.0.as_ref().and_then(|v| v.downcast_ref::<AXValue>()) else { return false };
        let mut error = AXError::Success;
        // SAFETY: the type is asked for first, and an AXError is what a value of this type holds.
        let is = unsafe {
            v.r#type() == AXValueType::AXError
                && v.value(AXValueType::AXError, NonNull::from(&mut error).cast())
        };
        is && !matches!(error, AXError::NoValue | AXError::AttributeUnsupported)
    }
}

/// The names of several questions, made once.
pub(crate) struct Names(CFRetained<CFArray<CFString>>, usize);

// SAFETY: an array that nobody changes, counted atomically.
unsafe impl Send for Names {}
// SAFETY: the same.
unsafe impl Sync for Names {}

impl Names {
    pub(crate) fn new(names: &[&'static str]) -> Names {
        let all: Vec<_> = names.iter().map(|n| CFString::from_static_str(n)).collect();
        Names(CFArray::from_retained_objects(&all), names.len())
    }
}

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
    /// The app itself.
    pub(crate) fn app(pid: i32) -> El {
        // SAFETY: takes any number; one that is no app gives an element that answers nothing.
        El(unsafe { AXUIElement::new_application(pid) })
    }

    /// The app that gets what is typed. Not always the one in front. Nothing if the system can't say.
    pub(crate) fn typed_into(until: Moment) -> Option<i32> {
        // SAFETY: takes nothing and gives an element of ours.
        let all = El(unsafe { AXUIElement::new_system_wide() });
        let app = all.get("AXFocusedApplication", until).ok()?.element()?;
        let mut pid = 0;
        // SAFETY: `pid` is ours to write to.
        let error = unsafe { app.0.pid(NonNull::from(&mut pid)) };
        (error == AXError::Success).then_some(pid)
    }

    /// The window server's number of a window. Apple has no public way from one to the other.
    pub(crate) fn window(&self) -> Option<i64> {
        quirks::window_number(&self.0)
    }

    /// One thing about it.
    pub(crate) fn get(&self, name: &'static str, until: Moment) -> Result<Value, Lost> {
        self.hurry(until)?;
        let mut out: *const CFType = null();
        // SAFETY: `out` is ours to write to, and what it is given belongs to us.
        let (error, value) = unsafe {
            let e = self.0.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
            (e, NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)))
        };
        Self::answer(error, until).map(|()| Value(value))
    }

    /// Whether it takes another value for this. Asked before anything is done, since an error afterwards doesn't say
    /// whether the app did something. One that can't say may take it.
    pub(crate) fn takes(&self, name: &'static str, until: Moment) -> Result<bool, Lost> {
        self.hurry(until)?;
        let mut yes = 0;
        // SAFETY: `yes` is ours to write to.
        let error = unsafe {
            self.0.is_attribute_settable(&CFString::from_static_str(name), NonNull::from(&mut yes))
        };
        match Self::answer(error, until) {
            Ok(()) => Ok(yes != 0),
            Err(Lost::Nothing) => Ok(false),
            Err(Lost::Unclear) => Ok(true),
            Err(lost) => Err(lost),
        }
    }

    /// Gives one thing about it another value.
    pub(crate) fn set(&self, name: &'static str, to: &CFType, until: Moment) -> Result<(), Lost> {
        self.hurry(until)?;
        // SAFETY: the value is of the sort this name takes, or the app says no.
        let error = unsafe { self.0.set_attribute_value(&CFString::from_static_str(name), to) };
        Self::done(error, until)
    }

    /// Has it do something that it offers to do.
    pub(crate) fn perform(&self, action: &'static str, until: Moment) -> Result<(), Lost> {
        self.hurry(until)?;
        // SAFETY: any name may be given. One that it doesn't know is refused.
        let error = unsafe { self.0.perform_action(&CFString::from_static_str(action)) };
        Self::done(error, until)
    }

    /// The names of what it offers to do.
    pub(crate) fn actions(&self, until: Moment) -> Result<Vec<String>, Lost> {
        self.hurry(until)?;
        let mut out: *const CFArray = null();
        // SAFETY: `out` is ours to write to, and what it is given belongs to us: an array of names.
        let (error, names) = unsafe {
            let e = self.0.copy_action_names(NonNull::from(&mut out));
            let names = NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p));
            (e, names.map(|n| CFRetained::cast_unchecked::<CFArray<CFString>>(n)))
        };
        Self::answer(error, until)?;
        Ok(names.ok_or(Lost::Unclear)?.iter().map(|n| n.to_string()).collect())
    }

    /// What of this app is at this place on the screen.
    pub(crate) fn at(&self, at: CGPoint, until: Moment) -> Result<El, Lost> {
        self.hurry(until)?;
        let mut out: *const AXUIElement = null();
        // SAFETY: as above, and it is an element.
        let (error, found) = unsafe {
            let e = self.0.copy_element_at_position(at.x as f32, at.y as f32, NonNull::from(&mut out));
            (e, NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)))
        };
        Self::answer(error, until)?;
        found.map(El).ok_or(Lost::Nothing)
    }

    /// Its middle, on the screen.
    pub(crate) fn middle(&self, until: Moment) -> Result<CGPoint, Lost> {
        let (mut at, mut size) = (CGPoint::ZERO, CGSize::ZERO);
        let (corner, all) = (self.get("AXPosition", until)?, self.get("AXSize", until)?);
        // SAFETY: each is given only if it is of the sort that is named, and the places are ours.
        let known = unsafe {
            corner.write(AXValueType::CGPoint, NonNull::from(&mut at).cast())
                && all.write(AXValueType::CGSize, NonNull::from(&mut size).cast())
        };
        let middle = CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        if known { Ok(middle) } else { Err(Lost::Unclear) }
    }

    /// Has the app say when this happens, under this number. False if it couldn't be asked.
    pub(crate) fn tell(&self, to: &AXObserver, name: &'static str, key: usize, until: Moment) -> bool {
        if self.hurry(until).is_err() {
            return false;
        }
        let key = std::ptr::without_provenance_mut(key);
        // SAFETY: the number is only handed back, and never followed.
        let error = unsafe { to.add_notification(&self.0, &CFString::from_static_str(name), key) };
        !matches!(error, AXError::CannotComplete | AXError::APIDisabled | AXError::InvalidUIElement)
    }

    /// What became of something the app was to do. Late too if it broke off: it may have done it.
    fn done(error: AXError, until: Moment) -> Result<(), Lost> {
        match error {
            AXError::CannotComplete | AXError::Failure => Err(Lost::Late),
            // Only of the action itself does it say that there is none. These are about something else, and it may be done.
            AXError::NoValue | AXError::AttributeUnsupported => Err(Lost::Unclear),
            other => Self::answer(other, until),
        }
    }

    /// Gives the next question the time that is left, if any is.
    fn hurry(&self, until: Moment) -> Result<(), Lost> {
        let left = clock::left(until);
        if left < Duration::from_millis(1) {
            return Err(Lost::Late);
        }
        // SAFETY: takes a number, and keeps it on our side. Zero would mean six seconds, and it isn't zero.
        unsafe { self.0.set_messaging_timeout(left.as_secs_f32()) };
        Ok(())
    }

    fn answer(error: AXError, until: Moment) -> Result<(), Lost> {
        match error {
            AXError::Success => Ok(()),
            AXError::CannotComplete if clock::left(until) < Duration::from_millis(5) => Err(Lost::Late),
            AXError::InvalidUIElement => Err(Lost::Gone),
            AXError::APIDisabled => Err(Lost::Refused),
            AXError::NoValue
            | AXError::AttributeUnsupported
            | AXError::ActionUnsupported
            | AXError::NotificationUnsupported => Err(Lost::Nothing),
            _ => Err(Lost::Unclear),
        }
    }

    /// Several things about it, for the price of one question. As many answers as names.
    pub(crate) fn ask(&self, names: &Names, until: Moment) -> Result<Vec<Value>, Lost> {
        self.hurry(until)?;
        let mut out: *const CFArray = null();
        // SAFETY: `out` is ours to write to. What it is given belongs to us, so it is let go of in the end. The
        // array holds CF objects, one for each name.
        let (error, values) = unsafe {
            let options = AXCopyMultipleAttributeOptions(0);
            let e =
                self.0.copy_multiple_attribute_values(names.0.as_opaque(), options, NonNull::from(&mut out));
            let array = NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p));
            (e, array.map(|a| CFRetained::cast_unchecked::<CFArray<CFType>>(a)))
        };
        Self::answer(error, until)?;
        let values: Vec<Value> = values.iter().flat_map(|a| a.iter()).map(|v| Value(Some(v))).collect();
        if values.len() == names.1 { Ok(values) } else { Err(Lost::Unclear) }
    }

    /// The same about it and all that is in it, in one question. Nothing where that can't be had: then each
    /// has to be asked.
    pub(crate) fn ask_whole(&self, names: &Names, until: Moment) -> Whole {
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
