//! The same reading through hand-written declarations and unretained pointers: the least Rust can do.
use crate::session::Element;
use objc2_application_services::AXUIElement;
use std::ffi::{c_char, c_void};
use std::hash::{Hash, Hasher};
use std::ptr::{null, null_mut};

type Ref = *const c_void;
const UTF8: u32 = 0x0800_0100;
#[repr(C)]
struct Range { location: isize, length: isize }

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementCopyAttributeValue(e: Ref, name: Ref, out: *mut Ref) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(e: Ref, names: Ref, options: u32, out: *mut Ref) -> i32;
    fn AXUIElementGetTypeID() -> usize;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeArrayCallBacks: c_void;
    fn CFRetain(v: Ref) -> Ref;
    fn CFRelease(v: Ref);
    fn CFEqual(a: Ref, b: Ref) -> u8;
    fn CFHash(v: Ref) -> usize;
    fn CFGetTypeID(v: Ref) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFAttributedStringGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetCount(a: Ref) -> isize;
    fn CFArrayGetValueAtIndex(a: Ref, i: isize) -> Ref;
    fn CFArrayCreate(alloc: Ref, values: *const Ref, n: isize, callbacks: *const c_void) -> Ref;
    fn CFStringCreateWithBytes(alloc: Ref, bytes: *const u8, n: isize, encoding: u32, external: u8) -> Ref;
    fn CFStringGetLength(s: Ref) -> isize;
    fn CFStringGetCStringPtr(s: Ref, encoding: u32) -> *const c_char;
    fn CFStringGetBytes(s: Ref, range: Range, encoding: u32, loss: u8, external: u8, buf: *mut u8, max: isize, used: *mut isize) -> isize;
    fn CFAttributedStringGetString(s: Ref) -> Ref;
    fn CFBooleanGetValue(b: Ref) -> u8;
    fn CFNumberIsFloatType(n: Ref) -> u8;
    fn CFNumberGetValue(n: Ref, kind: isize, out: *mut c_void) -> u8;
}

pub struct El(Ref);
impl Clone for El {
    fn clone(&self) -> El { El(unsafe { CFRetain(self.0) }) }
}
impl Drop for El {
    fn drop(&mut self) { unsafe { CFRelease(self.0) } }
}
impl PartialEq for El {
    fn eq(&self, other: &El) -> bool { unsafe { CFEqual(self.0, other.0) != 0 } }
}
impl Eq for El {}
impl Hash for El {
    fn hash<H: Hasher>(&self, h: &mut H) { h.write_usize(unsafe { CFHash(self.0) }) }
}

/// SAFETY for all four: `v` is a live CF object.
unsafe fn string(v: Ref) -> String {
    unsafe {
        if CFGetTypeID(v) != CFStringGetTypeID() { return String::new() }
        let n = CFStringGetLength(v);
        let fast = CFStringGetCStringPtr(v, UTF8);
        if !fast.is_null() { return std::ffi::CStr::from_ptr(fast).to_string_lossy().into_owned() }
        let mut buf = vec![0u8; n as usize * 3];
        let mut used = 0;
        CFStringGetBytes(v, Range { location: 0, length: n }, UTF8, b'?', 0, buf.as_mut_ptr(), buf.len() as isize, &mut used);
        buf.truncate(used as usize);
        String::from_utf8(buf).unwrap_or_default()
    }
}
unsafe fn text(v: Ref) -> String {
    unsafe {
        let kind = CFGetTypeID(v);
        if kind == CFStringGetTypeID() { return string(v) }
        if kind == CFAttributedStringGetTypeID() { return string(CFAttributedStringGetString(v)) }
        if kind == CFBooleanGetTypeID() { return if CFBooleanGetValue(v) != 0 { "1" } else { "0" }.into() }
        if kind != CFNumberGetTypeID() { return String::new() }
        if CFNumberIsFloatType(v) != 0 {
            let mut x = 0f64;
            CFNumberGetValue(v, 6, (&raw mut x).cast());
            return x.to_string();
        }
        let mut x = 0i64;
        CFNumberGetValue(v, 4, (&raw mut x).cast());
        x.to_string()
    }
}
unsafe fn flag(v: Ref) -> Option<bool> { unsafe { (CFGetTypeID(v) == CFBooleanGetTypeID()).then(|| CFBooleanGetValue(v) != 0) } }
unsafe fn elements(v: Ref) -> Vec<El> {
    unsafe {
        if CFGetTypeID(v) != CFArrayGetTypeID() { return Vec::new() }
        let kind = AXUIElementGetTypeID();
        (0..CFArrayGetCount(v)).map(|i| CFArrayGetValueAtIndex(v, i)).filter(|e| CFGetTypeID(*e) == kind).map(|e| El(CFRetain(e))).collect()
    }
}
fn cf(s: &str) -> Ref { unsafe { CFStringCreateWithBytes(null(), s.as_ptr(), s.len() as isize, UTF8, 0) } }

pub struct Names(Ref);
impl Names {
    pub fn new(names: &[&'static str]) -> Names {
        let all: Vec<Ref> = names.iter().map(|n| cf(n)).collect();
        Names(unsafe { CFArrayCreate(null(), all.as_ptr(), all.len() as isize, &raw const kCFTypeArrayCallBacks) })
    }
}

impl El {
    pub fn app(pid: i32) -> El { El(unsafe { AXUIElementCreateApplication(pid) }) }
    pub fn of(ax: &AXUIElement) -> El { El(unsafe { CFRetain((&raw const *ax).cast()) }) }
    pub fn ax(&self) -> &AXUIElement { unsafe { &*self.0.cast() } }

    fn get<T>(&self, name: &str, take: impl FnOnce(Ref) -> T) -> Option<T> {
        unsafe {
            let (key, mut out) = (cf(name), null_mut::<c_void>().cast_const());
            AXUIElementCopyAttributeValue(self.0, key, &mut out);
            CFRelease(key);
            if out.is_null() { return None }
            let t = take(out);
            CFRelease(out);
            Some(t)
        }
    }
    pub fn elements(&self, name: &str) -> Vec<El> { self.get(name, |v| unsafe { elements(v) }).unwrap_or_default() }
    pub fn element(&self, name: &str) -> Option<El> { self.get(name, |v| unsafe { (CFGetTypeID(v) == AXUIElementGetTypeID()).then(|| El(CFRetain(v))) })? }
    pub fn string(&self, name: &str) -> String { self.get(name, |v| unsafe { text(v) }).unwrap_or_default() }

    pub fn read(&self, names: &Names) -> Option<Element> {
        unsafe {
            let mut v = null();
            AXUIElementCopyMultipleAttributeValues(self.0, names.0, 0, &mut v);
            if v.is_null() { return None }
            let at = |i| CFArrayGetValueAtIndex(v, i);
            let e = (CFArrayGetCount(v) == 10).then(|| Element {
                role: string(at(0)), subrole: string(at(1)), title: text(at(2)), description: text(at(3)), value: text(at(4)),
                enabled: flag(at(5)).unwrap_or(true), selected: flag(at(6)).unwrap_or(false),
                placeholder: text(at(7)), help: text(at(8)), children: elements(at(9)),
            });
            CFRelease(v);
            e
        }
    }
}
