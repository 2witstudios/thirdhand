//! Reading through objc2's bindings, as the rift window manager does.
use crate::session::Element;
use objc2_application_services::{AXCopyMultipleAttributeOptions, AXUIElement};
use objc2_core_foundation::{CFArray, CFAttributedString, CFBoolean, CFDictionary, CFEqual, CFHash, CFNumber, CFRetained, CFString, CFType};
use std::hash::{Hash, Hasher};
use std::ptr::{NonNull, null};

#[derive(Clone)]
pub struct El(CFRetained<AXUIElement>);

impl PartialEq for El {
    fn eq(&self, other: &El) -> bool { CFEqual(Some(&self.0), Some(&other.0)) }
}
impl Eq for El {}
impl Hash for El {
    fn hash<H: Hasher>(&self, h: &mut H) { h.write_usize(CFHash(Some(&self.0))) }
}

fn text(v: &CFType) -> String {
    if let Some(s) = v.downcast_ref::<CFString>() { return s.to_string() }
    if let Some(s) = v.downcast_ref::<CFAttributedString>() { return s.string().map(|s| s.to_string()).unwrap_or_default() }
    if let Some(b) = v.downcast_ref::<CFBoolean>() { return if b.as_bool() { "1" } else { "0" }.into() }
    if let Some(n) = v.downcast_ref::<CFNumber>() {
        return if n.is_float_type() { n.as_f64().unwrap_or_default().to_string() } else { n.as_i64().unwrap_or_default().to_string() };
    }
    String::new()
}
fn string(v: &CFType) -> String { v.downcast_ref::<CFString>().map(|s| s.to_string()).unwrap_or_default() }
fn flag(v: &CFType) -> Option<bool> { v.downcast_ref::<CFBoolean>().map(|b| b.as_bool()) }
fn elements(v: &CFType) -> Vec<El> {
    let Some(a) = v.downcast_ref::<CFArray>() else { return Vec::new() };
    // SAFETY: every value in a CFArray that Accessibility returns is a CF object.
    let a: &CFArray<CFType> = unsafe { a.cast_unchecked() };
    a.iter().filter_map(|e| e.downcast::<AXUIElement>().ok()).map(El).collect()
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    // Not in any header. What it takes is read from its own code: names that aren't empty, then options or nothing.
    fn AXUIElementCopyHierarchy(el: *const AXUIElement, names: *const CFArray, options: *const CFDictionary, out: *mut *const CFType) -> i32;
    static kAXUIElementCopyHierarchyArrayAttributesKey: &'static CFString;
    static kAXUIElementCopyHierarchyMaxDepthKey: &'static CFString;
    static kAXUIElementCopyHierarchyMaxArrayCountKey: &'static CFString;
    static kAXUIElementCopyHierarchyReturnAttributeErrorsKey: &'static CFString;
}
pub fn described(v: &CFType) -> String { objc2_core_foundation::CFCopyDescription(Some(v)).map(|s| s.to_string()).unwrap_or_default() }

pub struct Names(CFRetained<CFArray<CFString>>);
impl Names {
    pub fn new(names: &[&'static str]) -> Names { Names(CFArray::from_retained_objects(&names.iter().map(|n| CFString::from_static_str(n)).collect::<Vec<_>>())) }
}

impl El {
    pub fn app(pid: i32) -> El { El(unsafe { AXUIElement::new_application(pid) }) }
    pub fn of(ax: &AXUIElement) -> El { El(unsafe { CFRetained::retain(NonNull::from(ax)) }) }
    pub fn ax(&self) -> &AXUIElement { &self.0 }

    fn get(&self, name: &'static str) -> Option<CFRetained<CFType>> {
        let mut out: *const CFType = null();
        // SAFETY: on success `out` holds an object we own.
        unsafe {
            self.0.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
            NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
        }
    }
    pub fn elements(&self, name: &'static str) -> Vec<El> { self.get(name).map(|v| elements(&v)).unwrap_or_default() }
    pub fn element(&self, name: &'static str) -> Option<El> { self.get(name)?.downcast::<AXUIElement>().ok().map(El) }
    pub fn string(&self, name: &'static str) -> String { self.get(name).map(|v| text(&v)).unwrap_or_default() }

    /// Every attribute it has, and what is in it if that is short.
    pub fn about(&self) -> Vec<(String, String)> {
        let mut out: *const CFArray = null();
        // SAFETY: as in `get`; the array holds names.
        let names: Vec<String> = unsafe {
            self.0.copy_attribute_names(NonNull::from(&mut out));
            let Some(p) = NonNull::new(out.cast_mut()) else { return Vec::new() };
            CFRetained::cast_unchecked::<CFArray<CFString>>(CFRetained::from_raw(p)).iter().map(|n| n.to_string()).collect()
        };
        names.into_iter().map(|n| {
            let mut out: *const CFType = null();
            // SAFETY: as in `get`.
            let v = unsafe {
                self.0.copy_attribute_value(&CFString::from_str(&n), NonNull::from(&mut out));
                NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
            };
            let words = v.map(|v| { let t = text(&v); if t.is_empty() { format!("{} things", elements(&v).len()) } else { t.chars().take(60).collect() } });
            (n, words.unwrap_or_default().replace(['\t', '\n'], " "))
        }).collect()
    }

    /// It and all that is in it, in one question.
    pub fn hierarchy(&self, names: &Names, how: &str) -> Result<CFRetained<CFType>, i32> {
        let mut out: *const CFType = null();
        let follow = CFArray::from_retained_objects(&[CFString::from_static_str("AXChildren"), CFString::from_static_str("AXRows")]);
        // `depth3`, `most20`, `errors`, or a few of them joined by a plus.
        let given = |name: &str| how.split('+').find_map(|h| h.strip_prefix(name)).map(|n| CFNumber::new_i64(n.parse().unwrap_or(1)));
        // SAFETY: the keys are strings that live as long as the process; `out` is ours, and what it is given belongs to us.
        unsafe {
            let (mut keys, mut values): (Vec<&CFString>, Vec<&CFType>) = (Vec::new(), Vec::new());
            let (depth, most, yes) = (given("depth"), given("most"), CFBoolean::new(true));
            if how == "window" { keys.push(kAXUIElementCopyHierarchyArrayAttributesKey); values.push(follow.as_ref()) }
            if let Some(d) = &depth { keys.push(kAXUIElementCopyHierarchyMaxDepthKey); values.push(d.as_ref()) }
            if let Some(m) = &most { keys.push(kAXUIElementCopyHierarchyMaxArrayCountKey); values.push(m.as_ref()) }
            if how.contains("errors") { keys.push(kAXUIElementCopyHierarchyReturnAttributeErrorsKey); values.push(yes.as_ref()) }
            let options = CFDictionary::<CFString, CFType>::from_slices(&keys, &values);
            let options: *const CFDictionary = if keys.is_empty() { null() } else { options.as_opaque() };
            let e = AXUIElementCopyHierarchy(&*self.0, names.0.as_opaque(), options, &mut out);
            if e != 0 { return Err(e) }
            NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)).ok_or(0)
        }
    }

    /// Asks for these and throws the answers away: only the time counts.
    pub fn probe(&self, names: &Names) {
        let mut out: *const CFArray = null();
        // SAFETY: as in `get`.
        unsafe {
            self.0.copy_multiple_attribute_values(names.0.as_opaque(), AXCopyMultipleAttributeOptions(0), NonNull::from(&mut out));
            drop(NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)));
        }
    }

    pub fn read(&self, names: &Names) -> Option<Element> {
        let mut out: *const CFArray = null();
        // SAFETY: as in `get`; the array holds CF objects, one for each name.
        let v: CFRetained<CFArray<CFType>> = unsafe {
            self.0.copy_multiple_attribute_values(names.0.as_opaque(), AXCopyMultipleAttributeOptions(0), NonNull::from(&mut out));
            CFRetained::cast_unchecked(CFRetained::from_raw(NonNull::new(out.cast_mut())?))
        };
        if v.len() != 10 { return None }
        let at = |i| v.get(i).expect("ten values");
        Some(Element {
            role: string(&at(0)), subrole: string(&at(1)), title: text(&at(2)), description: text(&at(3)), value: text(&at(4)),
            enabled: flag(&at(5)).unwrap_or(true), selected: flag(&at(6)).unwrap_or(false),
            placeholder: text(&at(7)), help: text(&at(8)), children: elements(&at(9)),
        })
    }
}
