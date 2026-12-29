//! Trial: what tells a part of a frame that says it is no page from a part of the page around it. It only asks and prints.

use std::ptr::NonNull;
use std::time::Duration;

use mac_hands::{Mac, clock};
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CFURL, CGPoint, CGSize};

use super::{raw, show};

const PARTS: &str = "<h1>Heading</h1><ul><li>One</li><li>Two <a href='/x'>link</a></li></ul><table><tr><th>A<td>b</table>\
<form><input aria-label=Name value=Ada><input type=password aria-label=Pass value=x><input type=checkbox aria-label=Tick>\
<select aria-label=Pick><option>P1<option>P2</select><textarea aria-label=Notes>Some notes</textarea><input type=file aria-label=File>\
<input type=date aria-label=Day><input type=range aria-label=Slide></form><img alt=Pic src='data:image/gif;base64,R0lGODlhAQABAAAAACw='>\
<svg width=20 height=20 role=img aria-label=Svg><circle r=5 /></svg><div contenteditable aria-label=Edit>Editable</div>\
<details open><summary>More</summary>Hidden words</details><video controls width=200 height=60></video><div id=s></div>\
<div role=dialog aria-label=Dlg><button>In dialog</button></div><canvas>Fallback</canvas><math><mi>x</mi></math>\
<script>s.attachShadow({mode:'open'}).innerHTML='<button>Shadow</button><p>Shadow text</p>'</script>";

const PAGES: [(&str, &str); 14] = [
    ("rich", "RICH"),
    ("starts-hidden", "<div hidden>No</div><input type=hidden><br>RICH"),
    ("none", "<iframe role=none src=OTHER/q/inner></iframe>"),
    ("none-first", "FIRST<iframe role=none src=OTHER/q/inner></iframe>"),
    ("presentation", "<iframe role=presentation src=OTHER/q/inner></iframe>"),
    ("named", "<iframe role=none title=Ad src=OTHER/q/inner></iframe>"),
    (
        "late",
        "<script>setTimeout(()=>{const f=document.createElement('iframe');f.setAttribute('role','none');f.src='OTHER/q/inner';document.body.append(f)},1500)</script>",
    ),
    (
        "switched",
        "<iframe id=f src=OTHER/q/inner></iframe><script>setTimeout(()=>f.setAttribute('role','none'),1500)</script>",
    ),
    ("nested", "<iframe role=none src=OTHER/q/nests></iframe>"),
    ("same", "<iframe role=none src=OWN/q/inner></iframe>"),
    ("srcdoc", "<iframe role=none srcdoc='<button>Inner button</button><p>Inner text</p>'></iframe>"),
    ("only-button", "<iframe role=none src=OTHER/q/button></iframe>"),
    ("only-picture", "<iframe role=none src=OTHER/q/picture></iframe>"),
    ("plain", "<iframe src=OTHER/q/inner></iframe>"),
];

pub(super) fn page(asked: &str, port: u16) -> Option<String> {
    let path = asked.split(' ').nth(1)?;
    let body = if let Some(name) = path.strip_prefix("/p/") {
        let (_, body) = PAGES.iter().find(|p| p.0 == name)?;
        let begins =
            if body.starts_with("FIRST") { "" } else { "<p>Outer text</p><button>Outer button</button>" };
        format!("{begins}{}<p>Outer end</p>", body.trim_start_matches("FIRST"))
    } else {
        match path.strip_prefix("/q/")? {
            "inner" => {
                "<p>Inner text</p><button>Inner button</button><input aria-label='Inner field'>".to_owned()
            }
            "button" => "<button aria-label='Inner button'></button>".to_owned(),
            "picture" => {
                "<img alt='Inner button' width=30 height=30 src='data:image/gif;base64,R0lGODlhAQABAAAAACw='>"
                    .to_owned()
            }
            "nests" => "<p>Middle text</p><iframe role=none src=OWN/q/inner></iframe>".to_owned(),
            _ => return None,
        }
    };
    let at = |host: &str| format!("http://{host}:{port}");
    let body =
        body.replace("RICH", PARTS).replace("OTHER", &at("localhost")).replace("OWN", &at("127.0.0.1"));
    let name = path.rsplit('/').next()?;
    Some(format!("<!doctype html><title>Probe {name}</title>{body}"))
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

fn get(el: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn asks(el: &AXUIElement, name: &str, about: &CFType) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: as above.
    unsafe {
        let _ =
            el.copy_parameterized_attribute_value(&CFString::from_str(name), about, NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn text(el: &AXUIElement, name: &str) -> String {
    let value = get(el, name);
    let value = value.as_deref().and_then(|v| {
        v.downcast_ref::<CFString>()
            .map(ToString::to_string)
            .or_else(|| v.downcast_ref::<CFURL>().map(|u| u.string().to_string()))
    });
    value.unwrap_or_default()
}

fn kids(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    let Some(all) = get(el, "AXChildren").and_then(|v| v.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    // SAFETY: a list of elements, and each kept for longer than the list is.
    (0..all.count())
        .filter_map(|n| unsafe {
            NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p))
        })
        .collect()
}

fn called(el: &AXUIElement) -> String {
    let words = ["AXTitle", "AXDescription", "AXValue"].iter().map(|n| text(el, n)).find(|t| !t.is_empty());
    format!("{} {:?}", text(el, "AXRole"), words.unwrap_or_default())
}

fn hit(app: &AXUIElement, el: &AXUIElement) -> Option<CFRetained<AXUIElement>> {
    let (mut at, mut size) = (CGPoint::ZERO, CGSize::ZERO);
    let (p, s) =
        (get(el, "AXPosition")?.downcast::<AXValue>().ok()?, get(el, "AXSize")?.downcast::<AXValue>().ok()?);
    let mut out: *const AXUIElement = std::ptr::null();
    // SAFETY: a point and a size, each into a place of its kind, and what is found belongs to us.
    unsafe {
        p.value(AXValueType::CGPoint, NonNull::from(&mut at).cast());
        s.value(AXValueType::CGSize, NonNull::from(&mut size).cast());
        let (x, y) = ((at.x + size.width / 2.0) as f32, (at.y + size.height / 2.0) as f32);
        let _ = app.copy_element_at_position(x, y, NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

/// The page, which is the outermost thing with that role.
fn area(el: &AXUIElement, deep: usize) -> Option<CFRetained<AXUIElement>> {
    if deep > 25 {
        return None;
    }
    kids(el)
        .into_iter()
        .find_map(|kid| if text(&kid, "AXRole") == "AXWebArea" { Some(kid) } else { area(&kid, deep + 1) })
}

fn walk(app: &AXUIElement, page: &AXUIElement, el: &AXUIElement, deep: usize, spent: &mut (Duration, u32)) {
    let same = |name: &str| match (get(page, name), get(el, name)) {
        (Some(a), Some(b)) if a == b => "same",
        (Some(_), Some(_)) => "OTHER",
        (_, None) => "none",
        (None, _) => "only its own",
    };
    let from = clock::now();
    let start = get(el, "AXStartTextMarker");
    spent.0 += clock::now().since(from);
    spent.1 += 1;
    let its = start
        .as_deref()
        .and_then(|m| asks(el, "AXUIElementForTextMarker", m)?.downcast::<AXUIElement>().ok());
    let there = hit(app, el);
    let up = get(el, "AXParent").and_then(|v| v.downcast::<AXUIElement>().ok());
    println!(
        "       {}{}: start {}, end {}, top {}, window {}, starts at {}, hit {}, parent {}, url {:?}, frame {:?}, dom {:?}",
        "  ".repeat(deep),
        called(el),
        same("AXStartTextMarker"),
        same("AXEndTextMarker"),
        same("AXTopLevelUIElement"),
        same("AXWindow"),
        its.map_or("nothing".into(), |i| called(&i)),
        there.map_or("nothing".into(), |t| if *t == *el { "itself".into() } else { called(&t) }),
        up.map_or("nothing".into(), |p| text(&p, "AXRole")),
        text(el, "AXURL"),
        get(el, "AXIsRemoteFrame").is_some(),
        text(el, "AXDOMIdentifier"),
    );
    if deep < 12 {
        kids(el).iter().for_each(|kid| walk(app, page, kid, deep + 1, spent));
    }
}

pub(super) fn tries(browser: &str, port: u16) {
    let mac = Mac::default();
    for (name, _) in PAGES {
        println!("\n       ## {browser}, {name}");
        show(browser, port, &format!("http://127.0.0.1:{port}/p/{name}"));
        pause(4000);
        // By the hands once, as they ask Chrome for its pages.
        let Some(app) = hands::Hands::find(&mac, browser) else {
            println!("       not there");
            continue;
        };
        for _ in 0..40 {
            let read =
                hands::Hands::read(&mac, &app, hands::Scope::Whole, clock::now() + hands::LONGEST_CALL);
            if read.is_ok_and(|v| v.controls.iter().any(|c| c.in_page() && c.label.starts_with("Outer"))) {
                break;
            }
            pause(200);
        }
        let run = i32::try_from(app.run).unwrap();
        // SAFETY: takes any number.
        let of = unsafe { AXUIElement::new_application(run) };
        let window = get(&of, "AXFocusedWindow").and_then(|w| w.downcast::<AXUIElement>().ok());
        let Some(page) = window.and_then(|w| area(&w, 0)) else {
            println!("       no page");
            continue;
        };
        println!("       from inside up: {:?}", raw::above(run, "AXButton", "Inner button"));
        let names = {
            let mut names = None;
            // SAFETY: the place is ours to write to, and what it is given belongs to us.
            unsafe {
                let mut out: *const CFArray = std::ptr::null();
                let _ = page.copy_attribute_names(NonNull::from(&mut out));
                if let Some(p) = NonNull::new(out.cast_mut()) {
                    names = Some(CFRetained::from_raw(p));
                }
            }
            names.map_or(0, |n| n.count())
        };
        println!("       the page has {names} attributes");
        let mut spent = (Duration::ZERO, 0);
        walk(&of, &page, &page, 0, &mut spent);
        println!("       {} start markers in {:?}", spent.1, spent.0);
    }
}
