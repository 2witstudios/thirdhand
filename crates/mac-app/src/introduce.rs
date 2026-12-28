//! Contract C14: PurePoint's app says which process is the daemon that it started itself, and we believe it if the
//! signatures of both are right. Over XPC, because there the system puts on every message who sent it; a socket only
//! says who has it now.

use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::{NonNull, null_mut};
use std::sync::{Arc, Mutex, PoisonError};

use block2::{Block, RcBlock};
use objc2_core_foundation::CFRetained;
use objc2_security::{SecCSFlags, SecCode};

use crate::signature::{self, Token, Wanted};

/// Any of XPC's objects.
type Object = *mut c_void;

const LISTENS: u64 = 1;
const VERSION: i64 = 1;

/// Its size is of no matter: only its address is used.
#[repr(C)]
struct Kind([u8; 0]);

// All of these are in libSystem, which every program has.
unsafe extern "C" {
    static _xpc_type_connection: Kind;
    static _xpc_type_dictionary: Kind;
    fn xpc_get_type(object: Object) -> *const Kind;
    fn xpc_connection_create_mach_service(name: *const c_char, queue: *mut c_void, flags: u64) -> Object;
    fn xpc_connection_set_event_handler(connection: Object, handler: &Block<dyn Fn(Object)>);
    fn xpc_connection_resume(connection: Object);
    fn xpc_connection_send_message(connection: Object, message: Object);
    fn xpc_dictionary_create_reply(original: Object) -> Object;
    fn xpc_dictionary_get_int64(message: Object, key: *const c_char) -> i64;
    fn xpc_dictionary_get_data(message: Object, key: *const c_char, length: *mut usize) -> *const c_void;
    fn xpc_dictionary_set_bool(message: Object, key: *const c_char, value: bool);
    fn xpc_dictionary_set_string(message: Object, key: *const c_char, value: *const c_char);
    fn xpc_release(object: Object);
    fn SecCodeCreateWithXPCMessage(message: Object, flags: SecCSFlags, code: *mut *mut SecCode) -> i32;
}

fn is_a(object: Object, kind: *const Kind) -> bool {
    // SAFETY: XPC only gives us live objects.
    unsafe { xpc_get_type(object) == kind }
}

/// Who was introduced last, and why nobody was since. There is one daemon at a time, and another one takes its place.
#[derive(Clone, Default)]
pub struct Introduced(Arc<Mutex<(Option<Token>, Option<String>)>>);

/// Why an introduction counts for nothing, and whether it was PurePoint's app that sent it, in whatever version.
struct No {
    why: String,
    from_app: bool,
}

impl Introduced {
    /// Whether this process is the one. A token is only ever that of one process that runs one program, so nobody
    /// else can come to have it.
    pub fn is(&self, token: &Token) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).0.as_ref() == Some(token)
    }

    /// Why a daemon isn't the one, for a person to read.
    pub fn why(&self) -> String {
        match &*self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            (_, Some(why)) => format!("PurePoint's app introduced its daemon, and that was refused: {why}"),
            (Some(_), None) => "PurePoint's app introduced another daemon, not this one".to_owned(),
            (None, None) => "PurePoint's app hasn't introduced its daemon yet".to_owned(),
        }
    }

    /// Keeps what became of an introduction. Any program can send one, and only PurePoint's app has a say in what is shown.
    fn keep(&self, judged: &Result<Token, No>) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match judged {
            Ok(token) => *kept = (Some(*token), None),
            Err(no) if no.from_app => kept.1 = Some(no.why.clone()),
            Err(_) => {}
        }
    }
}

/// Who may introduce, and whom.
pub struct Wants {
    /// PurePoint's app, from the version on that may.
    pub app: Wanted,
    /// Any version of it. An older one hears that it is too old, and no more.
    pub any: Wanted,
    /// Its daemon.
    pub daemon: Wanted,
}

/// Hears introductions at a mach service that launchd keeps for us, for as long as the process lives. `heard` is told
/// what became of each, for the log.
pub fn listen(
    service: &str,
    wants: Wants,
    heard: impl Fn(&Result<(), String>) + Send + Sync + 'static,
) -> Result<Introduced, String> {
    let name = CString::new(service).map_err(|e| e.to_string())?;
    let introduced = Introduced::default();
    let keep = introduced.clone();
    let hears = Arc::new(move |message: Object| {
        let judged = judge(message, &wants);
        keep.keep(&judged);
        let judged = judged.map(drop).map_err(|no| no.why);
        heard(&judged);
        judged
    });
    // SAFETY: the name ends with a zero, and none is given for the queue.
    let listener = unsafe { xpc_connection_create_mach_service(name.as_ptr(), null_mut(), LISTENS) };
    if listener.is_null() {
        return Err("macOS gave no place to listen at".to_owned());
    }
    let handler = RcBlock::new(move |peer: Object| {
        if !is_a(peer, &raw const _xpc_type_connection) {
            return;
        }
        let hears = Arc::clone(&hears);
        let handler = RcBlock::new(move |message: Object| {
            if is_a(message, &raw const _xpc_type_dictionary) {
                answer(peer, message, hears(message));
            }
        });
        // SAFETY: XPC keeps the connection and a copy of the block for as long as either is needed.
        unsafe {
            xpc_connection_set_event_handler(peer, &handler);
            xpc_connection_resume(peer);
        }
    });
    // SAFETY: the same. Nobody lets go of the listener, so it stays.
    unsafe {
        xpc_connection_set_event_handler(listener, &handler);
        xpc_connection_resume(listener);
    }
    Ok(introduced)
}

/// Whom this message introduces, or why nobody.
fn judge(message: Object, wants: &Wants) -> Result<Token, No> {
    let sender = sender(message).map_err(|why| No { why, from_app: false })?;
    signature::runs_as(&sender, &wants.app).map_err(|why| {
        let from_app = signature::runs_as(&sender, &wants.any).is_ok();
        let old = "this version of the app is too old".to_owned();
        No { why: if from_app { old } else { format!("the sender: {why}") }, from_app }
    })?;
    daemon(message, wants).map_err(|why| No { why, from_app: true })
}

fn sender(message: Object) -> Result<CFRetained<SecCode>, String> {
    let mut sender = null_mut();
    // SAFETY: the message is live, and one pointer is written.
    let said = unsafe { SecCodeCreateWithXPCMessage(message, SecCSFlags::empty(), &mut sender) };
    let sender = NonNull::new(sender).filter(|_| said == 0).ok_or("whoever sent it is gone")?;
    // SAFETY: it is ours to release, by the function's name.
    Ok(unsafe { CFRetained::from_raw(sender) })
}

/// The daemon that a message of the app's own names.
fn daemon(message: Object, wants: &Wants) -> Result<Token, String> {
    // SAFETY: the message is live, and the key ends with a zero.
    if unsafe { xpc_dictionary_get_int64(message, c"version".as_ptr()) } != VERSION {
        return Err("another version of the contract".to_owned());
    }
    let mut length = 0;
    // SAFETY: the same, and the length is written.
    let data = unsafe { xpc_dictionary_get_data(message, c"daemon".as_ptr(), &mut length) };
    if data.is_null() || length != size_of::<Token>() {
        return Err("no audit token in it".to_owned());
    }
    // SAFETY: it has that many bytes, and stays for as long as the message.
    let token = unsafe { *data.cast::<Token>() };
    signature::process(&token, &wants.daemon).map_err(|why| format!("the daemon: {why}"))?;
    Ok(token)
}

fn answer(peer: Object, message: Object, judged: Result<(), String>) {
    let text = |t: &CStr| t.as_ptr();
    // SAFETY: both are live, the texts end with a zero, and the reply is let go of once it is sent.
    unsafe {
        let reply = xpc_dictionary_create_reply(message);
        if reply.is_null() {
            return;
        }
        xpc_dictionary_set_bool(reply, text(c"vouched"), judged.is_ok());
        if let Err(why) = judged {
            let why = CString::new(why).unwrap_or_default();
            xpc_dictionary_set_string(reply, text(c"why"), why.as_ptr());
        }
        xpc_connection_send_message(peer, reply);
        xpc_release(reply);
    }
}

/// The process at the other end of a socket as it is now. Ask as soon as it connected.
pub fn peer(socket: &std::os::unix::net::UnixStream) -> Option<Token> {
    let (mut token, mut length) = ([0; 32], 32);
    // SAFETY: there is room for as many bytes as `length` says.
    let said = unsafe {
        let fd = std::os::fd::AsRawFd::as_raw_fd(socket);
        libc::getsockopt(fd, libc::SOL_LOCAL, libc::LOCAL_PEERTOKEN, (&raw mut token).cast(), &mut length)
    };
    (said == 0 && length == 32).then_some(token)
}

/// Which process a token is of. It is the sixth of the eight numbers in it, as `audit_token_to_pid` reads it.
pub fn number(token: &Token) -> Option<u32> {
    token.as_chunks::<4>().0.get(5).map(|n| u32::from_ne_bytes(*n))
}

#[cfg(test)]
#[path = "../tests/unit/introduce.rs"]
mod tests;
