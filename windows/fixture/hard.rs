//! The Windows twin of bench/hard/main.swift: three jobs that can go wrong, chosen by the program's name.
//! State comes only from what a control tells its app, never from what it shows. usage: HandOrders <state file>
use super::{WINDOW, add, item, text};
use serde_json::{Value, json};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, w};

const TBM_GETPOS: u32 = WM_USER;
const STATUS: i32 = 14;
const LIST: i32 = 20;
const SHIP: i32 = 21;
const HOLD: i32 = 22;
const NAME: i32 = 30;
const EMAIL: i32 = 31;
const TEAM: i32 = 32;
const ADD: i32 = 33;
const TABS: i32 = 40;
const APPLY: i32 = 41;
const THEMES: i32 = 42; // to 44
const MAIL: i32 = 45;
const CHAT: i32 = 46;
const VOLUME: i32 = 47;
const COPIES: i32 = 48;
const SPIN: i32 = 49;
const MORE: i32 = 50;
const EXTRA: i32 = 51;

struct Order { id: usize, who: &'static str, amount: usize, state: &'static str }
#[derive(Default)]
struct State { all: Value, rows: Vec<Order>, team: usize, saved: Vec<String>, pages: [Vec<isize>; 3] }
thread_local! { static S: RefCell<State> = RefCell::new(State::default()); }

fn save() {
    let out = std::env::args().nth(1).unwrap();
    std::fs::write(format!("{out}.new"), S.with_borrow(|s| s.all.to_string())).unwrap();
    std::fs::rename(format!("{out}.new"), out).unwrap();
}
fn set(k: &str, v: Value) { S.with_borrow_mut(|s| s.all[k] = v) }
fn status(t: &str) { unsafe { SetWindowTextW(item(STATUS).unwrap(), &HSTRING::from(t)).unwrap() } }
fn send(id: i32, m: u32, w: usize, l: isize) -> isize { unsafe { SendMessageW(item(id).unwrap(), m, Some(WPARAM(w)), Some(LPARAM(l))) }.0 }
fn label(t: &str, x: i32, y: i32) -> HWND { add(w!("STATIC"), t, 0, -1, [x, y, 260, 18]) }
fn button(t: &str, style: i32, id: i32, r: [i32; 4]) -> HWND { add(w!("BUTTON"), t, WS_TABSTOP.0 | style as u32, id, r) }

fn cell(row: usize, col: i32, t: &str) {
    let mut t: Vec<u16> = t.encode_utf16().chain([0]).collect();
    let it = LVITEMW { mask: LVIF_TEXT, iItem: row as i32, iSubItem: col, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
    send(LIST, if col == 0 { LVM_INSERTITEMW } else { LVM_SETITEMTEXTW }, if col == 0 { 0 } else { row }, &raw const it as isize);
}
fn first(i: usize) -> &'static str { if i % 4 == 0 { "Shipped" } else { "Pending" } }
/// 60 orders, more than fit on screen; customers repeat, so only number and amount tell rows apart.
fn orders() {
    let list = add(w!("SysListView32"), "Orders", (WS_BORDER | WS_TABSTOP).0 | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, LIST, [16, 16, 500, 260]);
    unsafe { SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, None, Some(LPARAM(LVS_EX_FULLROWSELECT as isize))) };
    for (i, (t, w)) in [("Order", 70), ("Customer", 160), ("Amount", 80), ("State", 100)].into_iter().enumerate() {
        let mut t: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let c = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH, cx: w, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
        send(LIST, LVM_INSERTCOLUMNW, i, &raw const c as isize);
    }
    for i in 0..60 {
        let o = Order { id: 1001 + i, who: ["Ana Silva", "Ben Okoro", "Ana Silva", "Chen Wei", "Dana Fox", "Ana Silvera"][i % 6], amount: 20 + i * 37 % 180, state: first(i) };
        for (c, t) in [format!("#{}", o.id), o.who.into(), format!("${}", o.amount), o.state.into()].iter().enumerate() { cell(i, c as i32, t) }
        S.with_borrow_mut(|s| s.rows.push(o));
    }
    button("Mark as shipped", 0, SHIP, [16, 290, 140, 26]);
    button("Mark as on hold", 0, HOLD, [16, 322, 140, 26]);
    set("changed", json!([]));
}
fn mark(to: &'static str) {
    let r = send(LIST, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    if r < 0 { return status("Select an order first") }
    let id = S.with_borrow_mut(|s| { s.rows[r as usize].state = to; s.rows[r as usize].id });
    cell(r as usize, 3, to);
    status(&format!("Order {id} is now {}", to.to_lowercase()));
    let changed: Vec<String> = S.with_borrow(|s| s.rows.iter().enumerate().filter(|(i, o)| o.state != first(*i)).map(|(_, o)| format!("{}:{}", o.id, o.state)).collect());
    set("changed", json!(changed));
    save();
}

const TEAMS: [&str; 4] = ["Choose…", "Sales", "Support", "Engineering"];
/// One contact at a time; the form clears after each, and one address is refused, a little late.
fn entry() {
    for (t, id, y) in [("Name", NAME, 16), ("Email", EMAIL, 66)] {
        label(t, 16, y);
        add(w!("EDIT"), "", (WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32, id, [16, y + 20, 260, 22]);
    }
    label("Team", 16, 116);
    add(w!("COMBOBOX"), "", WS_TABSTOP.0 | CBS_DROPDOWNLIST as u32, TEAM, [16, 136, 260, 200]);
    for t in TEAMS { send(TEAM, CB_ADDSTRING, 0, HSTRING::from(t).as_ptr() as isize); }
    send(TEAM, CB_SETCURSEL, 0, 0);
    button("Add contact", 0, ADD, [16, 180, 120, 26]);
    set("contacts", json!([]));
}
fn added() {
    let (name, email, team) = (text(item(NAME).unwrap()), text(item(EMAIL).unwrap()), S.with_borrow(|s| s.team));
    if name.is_empty() || !email.contains('@') || team == 0 { return status("Fill in every field") }
    if email == "sam@example.com" { return status("sam@example.com is taken. Use sam.reed@example.com for Sam Reed") }
    let saved = S.with_borrow_mut(|s| { s.saved.push(format!("{name}|{email}|{}", TEAMS[team])); s.team = 0; s.saved.clone() });
    set("contacts", json!(saved));
    save();
    status(&format!("Added {name} ({} so far)", saved.len()));
    for id in [NAME, EMAIL] { unsafe { SetWindowTextW(item(id).unwrap(), w!("")).unwrap() } }
    send(TEAM, CB_SETCURSEL, 0, 0);
}

/// Settings over three tabs: a slider, a stepper, radio buttons, a disclosure, and two switches with the same name.
fn settings() {
    set_all(json!({"volume": 50, "backups": 3, "theme": "Light", "mailSound": false, "chatSound": false, "verify": false, "applied": false}));
    add(w!("SysTabControl32"), "", WS_TABSTOP.0 | WS_CLIPSIBLINGS.0, TABS, [16, 16, 500, 300]);
    for (i, t) in ["General", "Sounds", "Backup"].into_iter().enumerate() {
        let mut t: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let it = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
        send(TABS, TCM_INSERTITEMW, i, &raw const it as isize);
    }
    let radio = |t, i, more| button(t, BS_AUTORADIOBUTTON | more, THEMES + i, [36, 80 + 26 * i, 200, 22]);
    let one = vec![label("Theme", 36, 56), radio("Light", 0, WS_GROUP.0 as i32), radio("Dark", 1, 0), radio("Automatic", 2, 0)];
    send(THEMES, BM_SETCHECK, 1, 0);
    let two = vec![label("Mail", 36, 56), button("Play a sound", BS_AUTOCHECKBOX, MAIL, [36, 76, 200, 22]), label("Chat", 36, 106), button("Play a sound", BS_AUTOCHECKBOX, CHAT, [36, 126, 200, 22]),
        label("Alert volume", 36, 160), add(w!("msctls_trackbar32"), "", WS_TABSTOP.0, VOLUME, [36, 180, 260, 30])];
    send(VOLUME, TBM_SETRANGE, 1, 100 << 16);
    send(VOLUME, TBM_SETPOS, 1, 50);
    let mut three = vec![label("Backups to keep", 36, 56), add(w!("EDIT"), "3", (WS_BORDER | WS_TABSTOP).0 | ES_NUMBER as u32, COPIES, [36, 76, 60, 22])];
    three.push(add(w!("msctls_updown32"), "", UDS_SETBUDDYINT | UDS_AUTOBUDDY | UDS_ALIGNRIGHT | UDS_ARROWKEYS, SPIN, [0, 0, 0, 0]));
    send(SPIN, UDM_SETRANGE32, 1, 20);
    send(SPIN, UDM_SETPOS32, 0, 3);
    three.push(button("Advanced", BS_AUTOCHECKBOX | BS_PUSHLIKE, MORE, [36, 110, 100, 24]));
    three.push(button("Verify after backup", BS_AUTOCHECKBOX, EXTRA, [36, 144, 200, 22]));
    S.with_borrow_mut(|s| s.pages = [one, two, three].map(|p| p.into_iter().map(|h| h.0 as isize).collect()));
    button("Apply", 0, APPLY, [16, 326, 100, 26]);
    show();
}
fn set_all(v: Value) { S.with_borrow_mut(|s| s.all = v) }
fn show() {
    let at = send(TABS, TCM_GETCURSEL, 0, 0) as usize;
    let pages = S.with_borrow(|s| s.pages.clone());
    for (i, p) in pages.iter().enumerate() { for h in p { let _ = unsafe { ShowWindow(HWND(*h as _), if i == at { SW_SHOWNA } else { SW_HIDE }) }; } }
    let more = at == 2 && send(MORE, BM_GETCHECK, 0, 0) == 1;
    unsafe { let _ = ShowWindow(item(EXTRA).unwrap(), if more { SW_SHOWNA } else { SW_HIDE }); let _ = EnableWindow(item(EXTRA).unwrap(), more); }
}
fn change(k: &str, v: Value) { set(k, v); set("applied", json!(false)); status("Not applied"); save() }

pub fn build(job: &str) {
    unsafe { let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: 8, dwICC: ICC_LISTVIEW_CLASSES | ICC_TAB_CLASSES | ICC_BAR_CLASSES | ICC_UPDOWN_CLASS }); }
    set_all(json!({}));
    match job { "handorders" => orders(), "handentry" => entry(), _ => settings() }
    add(w!("STATIC"), "Ready", 0, STATUS, [16, 356, 500, 20]);
    save();
}

/// True if this module handled the message.
pub fn event(msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    let (id, what) = ((wp.0 & 0xffff) as i32, (wp.0 >> 16) as u32);
    let on = || json!(send(id, BM_GETCHECK, 0, 0) == 1);
    match msg {
        WM_COMMAND if what == 0 => match id {
            SHIP => mark("Shipped"),
            HOLD => mark("On hold"),
            ADD => { status("Adding…"); unsafe { SetTimer(Some(WINDOW.get()), 2, 250, None) }; }
            APPLY => { set("applied", json!(true)); status("Applied"); save() }
            _ if (THEMES..THEMES + 3).contains(&id) => change("theme", json!(["Light", "Dark", "Automatic"][(id - THEMES) as usize])),
            MAIL => change("mailSound", on()),
            CHAT => change("chatSound", on()),
            EXTRA => change("verify", on()),
            MORE => show(),
            _ => {}
        },
        WM_COMMAND if id == TEAM && what == CBN_SELCHANGE => { let at = send(TEAM, CB_GETCURSEL, 0, 0) as usize; S.with_borrow_mut(|s| s.team = at) }
        WM_COMMAND if id == COPIES && what == EN_CHANGE && item(STATUS).is_some() => { if let Ok(n) = text(item(COPIES).unwrap()).parse::<i32>() { change("backups", json!(n)) } }
        WM_HSCROLL => change("volume", json!(send(VOLUME, TBM_GETPOS, 0, 0))),
        WM_TIMER if wp.0 == 2 => { unsafe { KillTimer(Some(WINDOW.get()), 2).unwrap() }; added() }
        WM_NOTIFY => { if unsafe { (*(lp.0 as *const NMHDR)).code } == TCN_SELCHANGE { show() } }
        _ => return false,
    }
    true
}
