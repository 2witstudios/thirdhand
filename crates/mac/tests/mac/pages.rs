//! The server that has the pages, and the forbidden website's own.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;

use super::cases::{CASES, TURNS};

/// When a paper was sent last.
pub(super) static SENT: Mutex<Option<hands::Moment>> = Mutex::new(None);
/// Where the browser is to go next. The page that it shows asks for it.
pub(super) static NEXT: Mutex<Option<String>> = Mutex::new(None);
/// What was done on a page, as it tells the server.
pub(super) static DID: Mutex<Vec<String>> = Mutex::new(Vec::new());

const PARTS: &str = "<p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'>\
  <script>onkeydown=()=>{fetch('/did?key')}</script>";
const DOT: &str = "data:image/gif;base64,R0lGODlhAQABAAAAACw=";

/// It waits for the next page and writes nothing, and goes there in the same tab. Only the tab in sight does.
const GOES_ON: &str = "<script>setInterval(()=>document.hidden||fetch('/next').then(a=>a.text()).then(t=>{if(t)location.replace(t)}),250)</script>";

/// The forbidden website's page, where all of it can be written in.
fn written(how: &str, title: &str) -> String {
    let (html, body) = (
        if how == "html" { " contenteditable" } else { "" },
        if how == "body" { " contenteditable" } else { "" },
    );
    let script = if how == "design" { "<script>document.designMode='on'</script>" } else { "" };
    format!("<!doctype html><html{html}><title>{title}</title><body{body}>{PARTS}{script}")
}

fn page(path: &str, port: u16) -> Option<String> {
    let path = path.split('?').next()?;
    let at = |host: &str| format!("http://{host}:{port}");
    let (here, there) = (at("127.0.0.1"), at("localhost"));
    let set = |body: &str| {
        [
            ("PICTURE", "/i/picture"),
            ("PAPER", "/i/paper"),
            ("UNSELECTABLE", "/i/unselectable"),
            ("CURSOR", "/i/cursor"),
            ("WRITTEN", "/i/written"),
            ("TABLE", "/i/table"),
            ("MANY", "/i/many"),
            ("HOLDS", "/i/holds"),
            ("BODY", "/i/body"),
            ("THERE", "/i/inner"),
        ]
        .iter()
        .fold(body.to_owned(), |all, (word, path)| all.replace(word, &format!("{there}{path}")))
        .replace("HERE", &format!("{here}/i/inner"))
        .replace("LONG", &"%20".repeat(3500))
        .replace("DOT", DOT)
        .replace("AFTER", "7000")
    };
    if let Some(name) = path.strip_prefix("/i/") {
        if let Some(how) = name.strip_prefix("written-") {
            return Some(written(how, "Inner title"));
        }
        let body = match name {
            "inner" => PARTS.to_owned(),
            "cursor" => format!(
                "{PARTS}<script>const i=document.querySelector('input');i.focus();setInterval(()=>i.focus(),200)</script>"
            ),
            "body" => format!("{PARTS}<script>setInterval(()=>window.focus(),200)</script>"),
            "many" => format!("{PARTS}{}", (0..12).map(|n| format!("<p>Inner {n}</p>")).collect::<String>()),
            "table" => {
                let rows = (0..60).map(|n| format!("<tr><td>Inner row {n}</td><td><button onclick=\"fetch('/did?inner')\">Inner go {n}</button></td></tr>"));
                format!("{PARTS}<table border=1>{}</table>", rows.collect::<String>())
            }
            "holds" => set("<p>Inner middle</p><iframe role=none src=HERE></iframe>"),
            "unselectable" => format!("<style>*{{user-select:none;-webkit-user-select:none}}</style>{PARTS}"),
            "picture" => format!("<img alt='Inner button' width=30 height=30 src='{DOT}'>"),
            _ => return None,
        };
        return Some(format!("<!doctype html><title>Inner title</title>{body}"));
    }
    let name = path.strip_prefix("/p/")?;
    let (_, body) = CASES.iter().map(|c| (c.0, c.1)).chain(TURNS.iter().copied()).find(|c| c.0 == name)?;
    if name.starts_with("top-") {
        return Some(written(body, &format!("Case {name}.")) + GOES_ON);
    }
    let around = if body.starts_with("ALONE") {
        body.trim_start_matches("ALONE").to_owned()
    } else {
        format!(
            "<p>Outer text</p><button onclick=\"fetch('/did?outer')\">Outer button</button>{body}<p>Outer end</p>"
        )
    };
    Some(format!("<!doctype html><meta charset=utf-8><title>Case {name}.</title>{GOES_ON}{}", set(&around)))
}

/// A page of paper with these words on it.
fn paper() -> Vec<u8> {
    let words = "BT /F1 24 Tf 40 100 Td (Inner paper) Tj ET";
    let parts = [
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>"
            .to_owned(),
        format!("<</Length {}>>stream\n{words}\nendstream", words.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
    ];
    let (mut all, mut starts) = ("%PDF-1.4\n".to_owned(), String::new());
    for (n, part) in (1..).zip(&parts) {
        starts += &format!("{:010} 00000 n \n", all.len());
        all += &format!("{n} 0 obj{part}endobj\n");
    }
    let at = all.len();
    all += &format!(
        "xref\n0 6\n0000000000 65535 f \n{starts}trailer<</Size 6/Root 1 0 R>>\nstartxref\n{at}\n%%EOF\n"
    );
    all.into_bytes()
}

fn answer(mut to: TcpStream, port: u16) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    let path = asked.split(' ').nth(1).unwrap_or_default();
    if path.starts_with("/i/paper") || path.starts_with("/p/") {
        println!("       asked for: {asked:?} at {:?}", mac_hands::clock::now());
    }
    let (kind, body) = if path.starts_with("/i/paper") {
        ("application/pdf", paper())
    } else if let Some(what) = path.strip_prefix("/did?") {
        DID.lock().unwrap().push(what.to_owned());
        ("text/plain", Vec::new())
    } else if path == "/next" {
        ("text/plain", NEXT.lock().unwrap().take().unwrap_or_default().into_bytes())
    } else {
        ("text/html", page(path, port).unwrap_or_default().into_bytes())
    };
    let head =
        format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nConnection: close");
    let sent =
        write!(to, "{head}\r\nContent-Length: {}\r\n\r\n", body.len()).and_then(|()| to.write_all(&body));
    if path.starts_with("/i/paper") {
        println!("       sent: {sent:?}");
        *SENT.lock().unwrap() = Some(mac_hands::clock::now());
    }
}

pub(super) fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        // Each by itself: Chrome opens connections ahead of time, and asks nothing on them.
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to, port))));
    });
    port
}
