//! One request and what came of it. The difference that matters is between "never sent" and "nobody knows".

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
#[cfg(windows)]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(windows)]
use std::{fs, process};

use serde_json::Value;

#[cfg(unix)]
use crate::own::nameless;
use crate::programs::Programs;

/// What to send.
#[derive(Clone, Debug, Default)]
pub struct Request {
    /// GET, POST, PATCH, PUT or DELETE.
    pub method: String,
    /// The whole address.
    pub url: String,
    /// Names and values.
    pub headers: Vec<(String, String)>,
    /// What goes with it.
    pub body: Body,
}

/// What goes with a request.
#[derive(Clone, Debug, Default)]
pub enum Body {
    /// Nothing.
    #[default]
    None,
    /// JSON.
    Json(String),
    /// Part of a file.
    Part {
        /// The file. Nobody else can have changed it since it was fingerprinted.
        file: Arc<File>,
        /// Where the part begins.
        offset: u64,
        /// How long it is.
        length: u64,
    },
}

/// An answer.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    /// Such as 200.
    pub status: u16,
    /// The seconds the other side asks us to wait, if it says so.
    pub retry_after: Option<u64>,
    /// The body.
    pub body: String,
}

/// What came of a request.
#[derive(Clone, Debug)]
pub enum Sent {
    /// It was answered.
    Answered(Answer),
    /// It never left, so it can safely be sent again.
    NotSent(String),
    /// It may or may not have arrived.
    Unknown(String),
}

/// What carries requests: `curl`, or the practice copy of Apple in a test.
pub trait Wire {
    /// Sends one request, once.
    fn send(&self, request: &Request) -> Sent;
}

/// The system's own `curl`: its certificates and proxies are the person's, and it adds no crypto to ship.
#[derive(Debug)]
pub struct Curl {
    /// Where `curl` is.
    pub programs: Programs,
    /// The tool's own folder, for the parts of files on their way.
    pub keeps: Option<PathBuf>,
}

impl Wire for Curl {
    fn send(&self, request: &Request) -> Sent {
        if !safe(&request.url) {
            return Sent::NotSent("the address isn't https".to_owned());
        }
        let mut part = None;
        // Read from stdin, so neither the token nor a signed address shows in the list of processes.
        let mut config = format!("url = {}\nrequest = {}\n", quote(&request.url), quote(&request.method));
        for (name, value) in &request.headers {
            config += &format!("header = {}\n", quote(&format!("{name}: {value}")));
        }
        match &request.body {
            Body::None => {}
            Body::Json(text) => config += &format!("data-raw = {}\n", quote(text)),
            Body::Part { file, offset, length } => match cut(self.keeps.as_deref(), file, *offset, *length) {
                Ok(slice) => {
                    config += &format!("data-binary = {}\n", quote(&format!("@{}", slice.path())));
                    part = Some(slice);
                }
                Err(e) => return Sent::NotSent(format!("the file: {e}")),
            },
        }
        let limit = if part.is_some() { "3600" } else { "60" };
        let mut curl = self.programs.command("curl");
        // `-q` first: a person's own settings for curl could log everything.
        curl.args(["-q", "--silent", "--globoff", "--connect-timeout", "20", "--max-time", limit]);
        curl.args(["--write-out", "\n%{http_code} %header{retry-after}", "--config", "-"]);
        let errors = part.as_mut().map_or_else(Stdio::null, Slice::hand_over);
        let started = curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(errors).spawn();
        let mut child = match started {
            Ok(child) => child,
            Err(e) => return Sent::NotSent(format!("curl: {e}")),
        };
        let told = child.stdin.take().map(|mut i| i.write_all(config.as_bytes()));
        let out = match child.wait_with_output() {
            Ok(out) => out,
            Err(e) => return Sent::Unknown(format!("curl: {e}")),
        };
        drop(part);
        match (out.status.code(), told) {
            (Some(0), Some(Ok(()))) => read(&String::from_utf8_lossy(&out.stdout)),
            // Bad settings, no such host, no connection, no secure connection: nothing was sent.
            (Some(code @ (1..=7 | 35 | 58 | 60 | 77)), _) => {
                Sent::NotSent(format!("no connection (curl {code})"))
            }
            (code, _) => Sent::Unknown(format!("the connection was lost (curl {})", code.unwrap_or(-1))),
        }
    }
}

/// The body, then a last line with the status and what `Retry-After` said.
fn read(out: &str) -> Sent {
    let (body, last) = out.rsplit_once('\n').unwrap_or(("", out));
    let mut words = last.split(' ');
    match words.next().and_then(|s| s.parse().ok()) {
        Some(status) if status >= 200 => {
            let retry_after = words.next().and_then(|s| s.trim().parse().ok());
            Sent::Answered(Answer { status, retry_after, body: body.to_owned() })
        }
        _ => Sent::Unknown("the answer made no sense".to_owned()),
    }
}

/// Encrypted, or never leaving this machine, as in our tests.
pub fn safe(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:")
}

/// A value in curl's settings.
fn quote(text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r");
    format!("\"{text}\"")
}

/// Part of a file, in a file of its own that has no name: nobody can put something else into it before `curl` reads it.
/// `curl` has it where its errors would go, which it was told to keep to itself.
#[cfg(unix)]
struct Slice(Option<File>);

#[cfg(unix)]
impl Slice {
    fn new(folder: Option<&Path>) -> std::io::Result<Slice> {
        Ok(Slice(Some(nameless(folder)?)))
    }

    fn file(&self) -> std::io::Result<&File> {
        self.0.as_ref().ok_or_else(|| std::io::Error::other("it was given away"))
    }

    #[expect(clippy::unused_self, reason = "on Windows it has one of its own")]
    fn path(&self) -> String {
        "/dev/fd/2".to_owned()
    }

    fn hand_over(&mut self) -> Stdio {
        self.0.take().map_or_else(Stdio::null, Stdio::from)
    }
}

/// Part of a file, in a file of its own that is gone afterwards. While we hold it others can only read it.
#[cfg(windows)]
struct Slice(PathBuf, Option<File>);

#[cfg(windows)]
impl Slice {
    fn new(folder: Option<&Path>) -> std::io::Result<Slice> {
        use std::os::windows::fs::OpenOptionsExt as _;
        const SHARE_READ: u32 = 1;
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let path = crate::kept::ours(folder)?.join(format!("app-store-{}-{n}.slice", process::id()));
        let mut options = File::options();
        let file = options.read(true).write(true).create_new(true).share_mode(SHARE_READ).open(&path)?;
        Ok(Slice(path, Some(file)))
    }

    fn file(&self) -> std::io::Result<&File> {
        self.1.as_ref().ok_or_else(|| std::io::Error::other("it was given away"))
    }

    fn path(&self) -> String {
        self.0.display().to_string()
    }

    fn hand_over(&mut self) -> Stdio {
        Stdio::null()
    }
}

#[cfg(windows)]
impl Drop for Slice {
    fn drop(&mut self) {
        // Held open, it can't be deleted.
        self.1 = None;
        let _ = fs::remove_file(&self.0);
    }
}

fn cut(folder: Option<&Path>, mut from: &File, offset: u64, length: u64) -> std::io::Result<Slice> {
    let slice = Slice::new(folder)?;
    let mut to = slice.file()?;
    from.seek(SeekFrom::Start(offset))?;
    if std::io::copy(&mut from.take(length), &mut to)? != length {
        return Err(std::io::Error::other("shorter than Apple was told"));
    }
    to.seek(SeekFrom::Start(0))?;
    Ok(slice)
}

/// The JSON in an answer, or null if there is none.
pub fn json(answer: &Answer) -> Value {
    serde_json::from_str(&answer.body).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_encrypted_or_local() {
        assert!(safe("https://api.appstoreconnect.apple.com/v1/apps"));
        assert!(safe("http://127.0.0.1:8080/v1/apps"));
        assert!(!safe("http://api.appstoreconnect.apple.com/v1/apps"));
        assert!(!safe("http://127.0.0.1.example.com/"));
    }

    #[test]
    fn a_body_that_ends_in_lines_keeps_them() {
        let Sent::Answered(a) = read("{\n}\n\n429 30") else { panic!("not answered") };
        assert_eq!((a.status, a.retry_after, a.body.as_str()), (429, Some(30), "{\n}\n"));
        let Sent::Answered(a) = read("\n204 ") else { panic!("not answered") };
        assert_eq!((a.status, a.retry_after), (204, None));
        assert!(matches!(read("\n000 "), Sent::Unknown(_)));
    }
}
