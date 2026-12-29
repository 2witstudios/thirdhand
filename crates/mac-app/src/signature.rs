//! Which program something is, by its signature: a process, or an app on disk.
//!
//! A process is named by its audit token, never by its number. The system gives numbers out again; a token also holds a
//! version that changes with that, and whenever the process runs another program.

use std::path::Path;
use std::ptr::{NonNull, null, null_mut};

use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL, Type,
};
use objc2_security::{
    SecCSFlags, SecCode, SecRequirement, SecStaticCode, kSecCSCheckAllArchitectures, kSecCSCheckNestedCode,
    kSecCSSigningInformation, kSecCSStrictValidate, kSecCodeInfoEntitlementsDict, kSecCodeInfoFlags,
    kSecCodeInfoPList, kSecCodeInfoTeamIdentifier, kSecGuestAttributeAudit,
};

/// A process, for as long as it runs the program it runs now.
pub type Token = [u8; 32];

/// The hardened runtime, among a signature's flags.
const HARDENED: i64 = 0x10000;
/// With any of these another program can put its own code inside, and speak with this one's signature.
const OPEN: [&str; 3] = [
    "com.apple.security.get-task-allow",
    "com.apple.security.cs.disable-library-validation",
    "com.apple.security.cs.allow-dyld-environment-variables",
];

/// Which program is wanted.
#[derive(Clone)]
pub struct Wanted(CFRetained<SecRequirement>);

// SAFETY: a requirement never changes once it is made, and Apple's functions only read it.
unsafe impl Send for Wanted {}
// SAFETY: the same.
unsafe impl Sync for Wanted {}

impl Wanted {
    /// A program that a team signed with its Developer ID. `more` narrows it down further, in Apple's language for
    /// requirements.
    pub fn from_team(team: &str, identifier: &str, more: &str) -> Result<Wanted, String> {
        // They become part of a sentence that means something.
        let plain = |t: &str, also: &str| {
            !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || also.contains(c))
        };
        if !plain(team, "") || !plain(identifier, ".-") {
            return Err("that isn't a team and an identifier".to_owned());
        }
        Wanted::told(&format!(
            "anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
             and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
             and certificate leaf[subject.OU] = \"{team}\" and identifier \"{identifier}\" {more}"
        ))
    }

    /// A newer or older version of this very program: what macOS itself goes by when it decides whether a permission still
    /// counts. For a release that is our identifier and our team, and then Apple must have checked it too. A program
    /// that was signed for nobody has no other version.
    pub fn another_of_this() -> Result<Wanted, String> {
        let own = on_disk(&*this()?)?;
        let mut found = null_mut();
        // SAFETY: one pointer is written.
        let said = unsafe {
            SecCode::copy_designated_requirement(&own, SecCSFlags::empty(), NonNull::from(&mut found))
        };
        let own: CFRetained<SecRequirement> = owned(found.cast_const(), said, "it has no signature")?;
        let mut text = null();
        // SAFETY: the same.
        let said = unsafe { own.copy_string(SecCSFlags::empty(), NonNull::from(&mut text)) };
        let text = owned::<CFString>(text, said, "its requirement can't be read")?;
        let checked = if own_team().is_some() { " and notarized" } else { "" };
        Wanted::told(&format!("({text}){checked}"))
    }

    /// The same in Apple's language for requirements.
    pub fn told(text: &str) -> Result<Wanted, String> {
        let mut made = null_mut();
        // SAFETY: there is room for the one pointer that is written.
        let said = unsafe {
            SecRequirement::create_with_string(
                &CFString::from_str(text),
                SecCSFlags::empty(),
                NonNull::from(&mut made),
            )
        };
        owned(made.cast_const(), said, "the requirement can't be read").map(Wanted)
    }
}

/// What a function gave that hands over what it makes, or why there is nothing.
fn owned<T: Type>(made: *const T, said: i32, why: &str) -> Result<CFRetained<T>, String> {
    let made = NonNull::new(made.cast_mut()).filter(|_| said == 0);
    // SAFETY: it is ours to release, by the name of every function used here: "Copy" or "Create".
    made.map(|made| unsafe { CFRetained::from_raw(made) }).ok_or_else(|| format!("{why} ({said})"))
}

/// The program that runs as this process.
fn running(token: &Token) -> Result<CFRetained<SecCode>, String> {
    let token = CFData::from_bytes(token);
    // SAFETY: a constant of Apple's.
    let which = CFDictionary::from_slices(&[unsafe { kSecGuestAttributeAudit }], &[&*token]);
    let mut found = null_mut();
    // SAFETY: the dictionary has the key and the kind of value that are asked for, and one pointer is written.
    let said = unsafe {
        let flags = SecCSFlags::empty();
        SecCode::copy_guest_with_attributes(None, Some(which.as_opaque()), flags, NonNull::from(&mut found))
    };
    owned(found.cast_const(), said, "that process is gone, or runs another program now")
}

fn on_disk(code: &SecCode) -> Result<CFRetained<SecStaticCode>, String> {
    let mut found = null();
    // SAFETY: one pointer is written.
    let said = unsafe { code.copy_static_code(SecCSFlags::empty(), NonNull::from(&mut found)) };
    owned(found, said, "it isn't on the disk any more")
}

/// What the signature says of itself.
fn facts(code: &SecStaticCode) -> Result<CFRetained<CFDictionary<CFString, CFType>>, String> {
    let mut found = null();
    let flags = SecCSFlags(kSecCSSigningInformation);
    // SAFETY: one pointer is written.
    let said = unsafe { SecCode::copy_signing_information(code, flags, NonNull::from(&mut found)) };
    let found = owned(found, said, "its signature can't be read")?;
    // SAFETY: Apple's documentation: the keys are strings, and each value is an object.
    Ok(unsafe { CFRetained::cast_unchecked(found) })
}

/// Refuses a program that isn't the one wanted, was changed since it was signed, or lets others inside.
fn is(code: &SecStaticCode, wanted: &Wanted) -> Result<(), String> {
    let flags = kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate;
    // SAFETY: both are valid for the call.
    let said = unsafe { code.check_validity(SecCSFlags(flags), Some(&wanted.0)) };
    if said != 0 {
        return Err(format!("on the disk it isn't the program that is wanted, or was changed ({said})"));
    }
    let facts = facts(code)?;
    // SAFETY: a constant of Apple's.
    let flags = facts.get(unsafe { kSecCodeInfoFlags }).and_then(|f| f.downcast::<CFNumber>().ok());
    if flags.and_then(|f| f.as_i64()).unwrap_or(0) & HARDENED == 0 {
        return Err("it runs without the hardened runtime".to_owned());
    }
    // SAFETY: a constant of Apple's.
    let Some(rights) = facts.get(unsafe { kSecCodeInfoEntitlementsDict }) else { return Ok(()) };
    let rights = rights.downcast::<CFDictionary>().map_err(|_| "its entitlements can't be read")?;
    // SAFETY: entitlements are a property list, so the keys are strings and the values objects.
    let rights: CFRetained<CFDictionary<CFString, CFType>> = unsafe { CFRetained::cast_unchecked(rights) };
    for name in OPEN {
        let right = rights.get(&CFString::from_str(name));
        // Anything but a plain no counts as a yes.
        if right.is_some_and(|r| r.downcast::<CFBoolean>().map_or(true, |r| r.as_bool())) {
            return Err(format!("it lets other programs inside: {name}"));
        }
    }
    Ok(())
}

/// Refuses running code in the same way, and if what runs isn't what is on the disk.
pub(crate) fn runs_as(code: &SecCode, wanted: &Wanted) -> Result<(), String> {
    // SAFETY: both are valid for the call.
    let said = unsafe { code.check_validity(SecCSFlags::empty(), Some(&wanted.0)) };
    if said != 0 {
        return Err(format!("it isn't the program that is wanted ({said})"));
    }
    is(&*on_disk(code)?, wanted)
}

/// Refuses a process in the same way.
pub fn process(token: &Token, wanted: &Wanted) -> Result<(), String> {
    runs_as(&*running(token)?, wanted)
}

/// An app on the disk, which has to be the one wanted in the same way. Gives its version.
pub fn app(at: &Path, wanted: &Wanted) -> Result<String, String> {
    let url = CFURL::from_directory_path(at).ok_or("that isn't a path")?;
    let mut found = null();
    // SAFETY: one pointer is written.
    let said =
        unsafe { SecStaticCode::create_with_path(&url, SecCSFlags::empty(), NonNull::from(&mut found)) };
    let code = owned(found, said, "there is no app")?;
    is(&code, wanted)?;
    let facts = facts(&code)?;
    // SAFETY: a constant of Apple's.
    let about = facts.get(unsafe { kSecCodeInfoPList }).and_then(|p| p.downcast::<CFDictionary>().ok());
    // SAFETY: Info.plist is a property list: the keys are strings, and the values objects.
    let about: Option<CFRetained<CFDictionary<CFString, CFType>>> =
        about.map(|a| unsafe { CFRetained::cast_unchecked(a) });
    let version = about.and_then(|a| a.get(&CFString::from_static_str("CFBundleShortVersionString")));
    let version = version.and_then(|v| v.downcast::<CFString>().ok());
    version.map(|v| v.to_string()).ok_or_else(|| "it doesn't say its version".to_owned())
}

fn this() -> Result<CFRetained<SecCode>, String> {
    let mut found = null_mut();
    // SAFETY: one pointer is written.
    let said = unsafe { SecCode::copy_self(SecCSFlags::empty(), NonNull::from(&mut found)) };
    owned(found.cast_const(), said, "this program has no signature")
}

/// The team that signed this very program. None for one that was built here and there.
pub fn own_team() -> Option<String> {
    let own = this().ok()?;
    let facts = facts(&*on_disk(&own).ok()?).ok()?;
    // SAFETY: a constant of Apple's.
    let team = facts.get(unsafe { kSecCodeInfoTeamIdentifier })?.downcast::<CFString>().ok()?;
    Some(team.to_string())
}
