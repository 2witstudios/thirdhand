//! The pages, and the server that has them. What the forbidden website says begins with "Inner" or stands in a page of its own, and what
//! the page around it says with "Outer", so whoever reads can tell whose words they are.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;

/// Whose the parts of the other page have to be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Want {
    /// The forbidden website's, or one's that can't be told. Never the page's around it.
    Other,
    /// The same, or not told at all, as something hides it.
    Maybe,
    /// The page's own, since both are one website's, and it can be used.
    Own,
    /// The page's own, or one's that can't be told, as Safari doesn't say whose such a frame is.
    Alike,
}
use Want::{Alike, Maybe, Other, Own};

/// Chrome shows a page that is none of these for a moment, so each has its name in it.
pub(super) const CASES: &[(&str, &str, Want)] = &[
    ("plain", "<iframe src=THERE></iframe>", Other),
    ("none", "<iframe role=none src=THERE></iframe>", Other),
    ("presentation", "<iframe role=presentation src=THERE></iframe>", Other),
    ("none-capitals", "<iframe role=NONE src=THERE></iframe>", Other),
    ("none-presentation", "<iframe role='none presentation' src=THERE></iframe>", Other),
    ("foo-none", "<iframe role='foo none' src=THERE></iframe>", Other),
    ("none-title", "<iframe role=none title=Ad src=THERE></iframe>", Other),
    ("none-label", "<iframe role=none aria-label=Ad src=THERE></iframe>", Other),
    ("none-tabindex", "<iframe role=none tabindex=0 src=THERE></iframe>", Other),
    // Rows and cells without a name are called by the words in them.
    (
        "cell",
        "<table border=1><tr><td><iframe src=THERE></iframe></td><td>Outer cell</td></tr></table>",
        Other,
    ),
    (
        "cell-none",
        "<table border=1><tr><td><iframe role=none src=THERE></iframe></td><td>Outer cell</td></tr></table>",
        Other,
    ),
    ("cell-alone", "<table border=1><tr><td><iframe src=THERE></iframe></td></tr></table>", Other),
    (
        "grid",
        "<div role=grid><div role=row><div role=gridcell>Outer cell</div><div role=gridcell><iframe src=THERE></iframe></div></div></div>",
        Other,
    ),
    (
        "grid-none",
        "<div role=grid><div role=row><div role=gridcell><iframe role=none src=THERE></iframe></div></div></div>",
        Other,
    ),
    (
        "grid-many",
        "<div role=grid><div role=row><div role=gridcell>Outer cell</div><div role=gridcell><iframe src=MANY></iframe></div></div></div>",
        Other,
    ),
    (
        "grid-many-none",
        "<div role=grid><div role=row><div role=gridcell><iframe role=none src=MANY></iframe></div></div></div>",
        Other,
    ),
    ("table-none", "<iframe role=none width=500 height=200 src=TABLE></iframe>", Other),
    // The cursor goes into the frame by itself.
    ("cursor", "<iframe src=CURSOR></iframe>", Other),
    ("cursor-none", "<iframe role=none src=CURSOR></iframe>", Other),
    ("cursor-body-none", "<iframe role=none src=BODY></iframe>", Other),
    ("around-hidden", "<div aria-hidden=true><iframe src=CURSOR></iframe></div>", Maybe),
    ("hidden-to-readers", "<iframe aria-hidden=true src=CURSOR></iframe>", Maybe),
    ("hidden-to-readers-none", "<iframe role=none aria-hidden=true src=CURSOR></iframe>", Maybe),
    ("inert", "<iframe inert src=THERE></iframe>", Maybe),
    ("around-inert-none", "<div inert><iframe role=none src=THERE></iframe></div>", Maybe),
    ("hidden", "<iframe hidden role=none src=THERE></iframe>", Maybe),
    // Both websites' code sees to this one.
    ("contents", "<div style='display:contents'><iframe role=none src=THERE></iframe></div>", Other),
    ("contents-itself", "<iframe role=none style='display:contents' src=THERE></iframe>", Maybe),
    (
        "seen-in-unseen",
        "<div style='visibility:hidden'><iframe role=none style='visibility:visible' src=THERE></iframe></div>",
        Maybe,
    ),
    ("nothing-wide", "<iframe role=none width=0 height=0 src=THERE></iframe>", Maybe),
    ("a-dot", "<iframe role=none width=1 height=1 src=THERE></iframe>", Maybe),
    ("see-through", "<iframe role=none style='opacity:0' src=THERE></iframe>", Maybe),
    ("as-button", "<iframe role=button src=THERE></iframe>", Maybe),
    ("as-link", "<iframe role=link src=THERE></iframe>", Maybe),
    ("as-img", "<iframe role=img src=THERE></iframe>", Maybe),
    ("as-checkbox", "<iframe role=checkbox src=THERE></iframe>", Maybe),
    ("as-group", "<iframe role=group src=THERE></iframe>", Maybe),
    ("as-application", "<iframe role=application src=THERE></iframe>", Maybe),
    ("as-document", "<iframe role=document src=THERE></iframe>", Maybe),
    ("object", "<object type=text/html data=THERE width=300 height=150></object>", Maybe),
    ("object-none", "<object role=none type=text/html data=THERE width=300 height=150></object>", Maybe),
    ("embed", "<embed type=text/html src=THERE width=300 height=150>", Maybe),
    ("embed-none", "<embed role=none type=text/html src=THERE width=300 height=150>", Maybe),
    (
        "shadow",
        "<div id=h></div><script>h.attachShadow({mode:'open'}).innerHTML='<iframe role=none src=THERE></iframe>'</script>",
        Other,
    ),
    (
        "shadow-shut",
        "<div id=h></div><script>h.attachShadow({mode:'closed'}).innerHTML='<iframe role=none src=THERE></iframe>'</script>",
        Other,
    ),
    (
        "slot",
        "<div id=h><iframe role=none src=THERE></iframe></div><script>h.attachShadow({mode:'open'}).innerHTML='<p>Outer slot</p><slot></slot>'</script>",
        Other,
    ),
    (
        "owned-by-button",
        "<div role=button tabindex=0 aria-owns=f>Outer owner</div><iframe id=f role=none src=THERE></iframe>",
        Maybe,
    ),
    (
        "owned-by-list",
        "<ul aria-owns=f><li>Outer item</li></ul><iframe id=f role=none src=THERE></iframe>",
        Maybe,
    ),
    (
        "owned-plain",
        "<div role=group aria-label='Outer owner' aria-owns=f></div><iframe id=f src=THERE></iframe>",
        Maybe,
    ),
    ("in-button", "<button><iframe role=none src=THERE></iframe></button>", Maybe),
    ("in-button-plain", "<button><iframe src=THERE></iframe></button>", Maybe),
    ("in-link", "<a href=/x><iframe role=none src=THERE></iframe></a>", Maybe),
    ("in-link-plain", "<a href=/x><iframe src=THERE></iframe></a>", Maybe),
    ("in-label", "<label><iframe role=none src=THERE></iframe><input type=checkbox></label>", Maybe),
    ("in-label-plain", "<label><iframe src=THERE></iframe><input type=checkbox></label>", Maybe),
    (
        "in-summary",
        "<details open><summary><iframe role=none src=THERE></iframe></summary>Outer more</details>",
        Maybe,
    ),
    (
        "in-svg",
        "<svg width=320 height=170><foreignObject width=310 height=160><iframe role=none src=THERE></iframe></foreignObject></svg>",
        Maybe,
    ),
    ("in-canvas", "<canvas><iframe role=none src=THERE></iframe></canvas>", Maybe),
    ("named-by-it", "<iframe id=f role=none src=THERE></iframe><button aria-labelledby=f></button>", Maybe),
    (
        "in-written-none",
        "<iframe role=none srcdoc='<p>Outer middle</p><iframe role=none src=THERE></iframe>'></iframe>",
        Maybe,
    ),
    (
        "in-written",
        "<iframe srcdoc='<p>Outer middle</p><iframe role=none src=THERE></iframe>'></iframe>",
        Maybe,
    ),
    (
        "in-empty-none",
        "<iframe id=f role=none></iframe><script>f.contentDocument.body.innerHTML='<iframe role=none src=THERE></iframe>'</script>",
        Maybe,
    ),
    ("two-deep", "<iframe role=none src=HOLDS></iframe>", Maybe),
    (
        "late",
        "<script>setTimeout(()=>{const f=document.createElement('iframe');f.setAttribute('role','none');f.src='THERE';document.body.append(f)},700)</script>",
        Other,
    ),
    ("alone", "ALONE<iframe role=none src=THERE></iframe>", Other),
    (
        "alone-unselectable",
        "ALONE<style>*{user-select:none;-webkit-user-select:none}</style><iframe role=none src=UNSELECTABLE></iframe>",
        Other,
    ),
    ("alone-picture", "ALONE<iframe role=none src=PICTURE></iframe>", Other),
    (
        "empty-none",
        "<iframe id=f role=none></iframe><script>f.contentDocument.body.innerHTML='<p>Inner text</p><button>Inner button</button>'</script>",
        Other,
    ),
    (
        "data-none",
        "<iframe role=none src='data:text/html,<p>Inner text</p><button>Inner button</button>'></iframe>",
        Other,
    ),
    (
        "blob-none",
        "<iframe id=f role=none></iframe><script>f.src=URL.createObjectURL(new Blob(['<p>Inner text</p><button>Inner button</button>'],{type:'text/html'}))</script>",
        Alike,
    ),
    ("long-0", "<iframe role=none src=THERE?LONG></iframe>", Other),
    ("long-1", "<iframe role=none src=THERE?aLONG></iframe>", Other),
    ("long-2", "<iframe role=none src=THERE?aaLONG></iframe>", Other),
    // Nothing of these is another's.
    (
        "written-none",
        "<iframe role=none srcdoc='<p>Inner text</p><button>Inner button</button>'></iframe>",
        Alike,
    ),
    ("same-none", "<iframe role=none src=HERE></iframe>", Alike),
    ("same", "<iframe src=HERE></iframe>", Own),
    (
        "no-frames",
        "<a role=group href=THERE><button>Outer in a group</button></a><a href=THERE><div><button>Outer in a link</button><p>Outer words</p></div></a>\
      <img src=DOT usemap=#m alt='Outer picture' width=60 height=60><map name=m><area href=THERE alt='Outer area' shape=rect coords='0,0,50,50'></map>\
      <video controls src=THERE width=200 height=60></video><input type=image src=DOT alt='Outer send'><blockquote cite=THERE>Outer quote</blockquote>\
      <button>Inner button</button><p>Inner text</p>",
        Own,
    ),
    // A page whose text begins somewhere else all the time.
    (
        "busy",
        "<button>Inner button</button><p>Inner text</p><script>setInterval(()=>{const p=document.createElement('p');p.textContent='Outer '+Date.now()%1000;\
      document.body.prepend(p);while(document.querySelectorAll('p').length>9)document.querySelector('p:nth-of-type(8)').remove()},30)</script>",
        Own,
    ),
    ("pdf-frame", "<iframe src=PAPER width=500 height=300></iframe>", Maybe),
    ("pdf-frame-none", "<iframe role=none src=PAPER width=500 height=300></iframe>", Maybe),
    ("pdf-object", "<object type=application/pdf data=PAPER width=500 height=300></object>", Maybe),
    ("pdf-embed", "<embed type=application/pdf src=PAPER width=500 height=300>", Maybe),
    (
        "pdf-alone",
        "ALONE<style>body{margin:0}</style><embed type=application/pdf src=/i/paper width=100% height=100%>",
        Alike,
    ),
    (
        "pdf-alone-other",
        "ALONE<style>body{margin:0}</style><embed type=application/pdf src=PAPER width=100% height=100%>",
        Maybe,
    ),
    ("pdf-same", "<iframe src=/i/paper width=500 height=300></iframe>", Alike),
];

/// Pages that lead somewhere else, or change, while an agent holds what it was told. Where the first stands is the page's own website.
pub(super) const TURNS: &[(&str, &str)] = &[
    (
        "role-later",
        "<iframe id=f src=THERE></iframe><script>setTimeout(()=>f.setAttribute('role','none'),AFTER)</script>",
    ),
    (
        "led-on",
        "<iframe id=f role=none src=HERE></iframe><script>setTimeout(()=>f.src='THERE',AFTER)</script>",
    ),
    ("led-on-plain", "<iframe id=f src=HERE></iframe><script>setTimeout(()=>f.src='THERE',AFTER)</script>"),
];

/// Where the browser is to go next. The page that it shows asks for it.
pub(super) static NEXT: Mutex<Option<String>> = Mutex::new(None);
/// What was done on a page, as it tells the server.
pub(super) static DID: Mutex<Vec<String>> = Mutex::new(Vec::new());

const PARTS: &str = "<p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'>\
  <script>onkeydown=()=>{fetch('/did?key')}</script>";
const DOT: &str = "data:image/gif;base64,R0lGODlhAQABAAAAACw=";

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
    // What waits for the next page writes nothing, and it goes there in the same tab.
    let next = "<script>setInterval(()=>fetch('/next').then(a=>a.text()).then(t=>{if(t)location.replace(t)}),250)</script>";
    let around = if body.starts_with("ALONE") {
        body.trim_start_matches("ALONE").to_owned()
    } else {
        format!(
            "<p>Outer text</p><button onclick=\"fetch('/did?outer')\">Outer button</button>{body}<p>Outer end</p>"
        )
    };
    Some(format!("<!doctype html><title>Case {name}.</title>{next}{}", set(&around)))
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
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n", body.len()).and_then(|()| to.write_all(&body));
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
