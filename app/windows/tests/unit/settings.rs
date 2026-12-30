use std::cell::RefCell;
use std::io::Write;
use std::sync::Arc;

use engine::guard::{Question, Said};
use engine::{Engine, Limits};
use hands::fake::Fake;
use server::{Crypto, Peer, Signs, Window};

use super::*;
use crate::callers::Wanted;

/// Nobody is asked in these tests but by `put`, and whoever connects a phone picks its code.
struct Nobody(Option<&'static str>);

impl Window for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::No
    }
    fn confirm(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> bool {
        false
    }
    fn signs(&self) -> Option<&dyn Signs> {
        Some(self)
    }
    fn stop_key(&self, _: bool) -> Option<&'static str> {
        self.0
    }
}

impl Crypto for Nobody {
    /// The groups that a code stands among are AAAA, BBBB and so on.
    fn random(&self) -> Option<[u8; 32]> {
        Some(std::array::from_fn(|i| i as u8 / 4))
    }
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        windows_hands::signed::hash(of)
    }
    fn is_point(&self, _: &[u8; 65]) -> bool {
        true
    }
    fn signed(&self, _: &[u8; 65], _: &[u8; 32], _: &[u8; 64]) -> bool {
        false
    }
}

impl Signs for Nobody {
    fn computer(&self) -> String {
        "PC".to_owned()
    }
    fn locked(&self) -> bool {
        false
    }
    fn ask(&self, _: &Question, _: &str, _: &dyn Fn() -> bool) -> Said {
        Said::No
    }
    fn pick(&self, _: &str, _: usize, three: &[String; 3], _: &dyn Fn() -> bool) -> Option<Option<usize>> {
        Some(three.iter().position(|group| *group != group[..1].repeat(4)))
    }
    fn tell(&self, _: &str) {}
}

fn host(name: &str) -> Host {
    lacks(name, None)
}

/// One where the person has to know this of the stop key.
fn lacks(name: &str, lost: Option<&'static str>) -> Host {
    let note = std::env::temp_dir().join(format!("thirdhand-settings-{}-{name}", std::process::id()));
    let engine = Engine::new(Arc::new(Fake::new(Vec::new())), Limits::default());
    Host::new(engine, Box::new(Nobody(lost)), Box::new(server::Strangers), note.join("stopped"))
}

/// Connects the phone of this name, whose key is the `n`th of 26.
fn connect(host: &Host, n: usize, name: &str) {
    host.connects().unwrap();
    let key = format!("BK{}{}", char::from(b'A' + n as u8), "A".repeat(84));
    let had = host.phones().len();
    let (from, mut to) = std::io::pipe().unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| host.serve(from, std::io::sink(), Peer { process: None, token: None }));
        let about = serde_json::json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "tests", "version": "0"},
            "io.modelcontextprotocol/clientCapabilities": {}});
        let asks = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "dev.thirdhand/connect",
            "params": {"key": key, "name": name, "_meta": about}});
        writeln!(to, "{{\"thirdhand\":1,\"want\":\"mcp\"}}\n{asks}").unwrap();
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while host.phones().len() == had && std::time::Instant::now() < end {
            std::thread::yield_now();
        }
        drop(to);
    });
    assert_eq!(host.phones().len(), had + 1);
}

/// Presses these buttons one after the other, and gives all that was shown.
fn press(host: &Host, names: &[&str]) -> Vec<String> {
    presses(host, None, names)
}

fn presses(host: &Host, callers: Option<&Callers>, names: &[&str]) -> Vec<String> {
    let (left, shown) = (RefCell::new(names.iter()), RefCell::new(Vec::new()));
    let put = |heading: &str, words: &str, buttons: &[Button<'_>], old: &dyn Fn() -> bool| {
        let high = question::height(heading, words, buttons);
        assert!(!old() && high <= SMALL, "{high}: {words}");
        shown.borrow_mut().push(format!("{heading}\n{words}"));
        let next = left.borrow_mut().next().copied().unwrap_or("Close");
        let found = buttons.iter().find(|(name, _)| *name == next);
        found.unwrap_or_else(|| panic!("no {next} in {buttons:?}")).1
    };
    while turn(host, callers, &put) {}
    shown.into_inner()
}

/// The longest that can be said of the stop key.
const LOST: &str = "Ctrl+Alt+Escape doesn't work, because another app has it. To stop agents, click thirdhand's icon beside the clock, maybe under the arrow there, then “Stop agents”.";

/// What a screen of 1920 by 1080 at 150 %, or one of 1280 by 720, has beside the taskbar.
const SMALL: i32 = 672;

/// Those of a PC where PurePoint is installed.
fn callers(name: &str) -> Callers {
    let wanted = Wanted {
        programs: vec![std::env::current_exe().unwrap()],
        pipe: String::new(),
        since: Some([0, 1, 0]),
    };
    let kept = format!("test-settings-{name}-{}", std::process::id());
    assert!(windows_hands::kept::forget(&kept));
    Callers::new(Some(wanted), &kept, Box::new(|_| unreachable!("nobody asks but the settings")))
}

/// Shows them while this happens, and gives what stood there before and after.
fn meanwhile(host: &Host, first: &[&str], happens: &dyn Fn()) -> [String; 2] {
    let (left, shown) = (RefCell::new(first.iter()), RefCell::new(Vec::new()));
    let put = |heading: &str, words: &str, buttons: &[Button<'_>], old: &dyn Fn() -> bool| {
        if let Some(next) = left.borrow_mut().next() {
            return buttons.iter().find(|(name, _)| name == next).unwrap().1;
        }
        shown.borrow_mut().push(format!("{heading}\n{words}"));
        if shown.borrow().len() > 1 {
            return Pressed::Dont;
        }
        assert!(!old());
        happens();
        assert!(old(), "it stands there with old words");
        Pressed::Nothing
    };
    while turn(host, None, &put) && shown.borrow().len() < 2 {}
    shown.into_inner().try_into().unwrap()
}

#[test]
fn what_changes_meanwhile_is_there_at_once() {
    let host = host("meanwhile");
    let [before, after] = meanwhile(&host, &[], &|| connect(&host, 0, "Blue"));
    assert!(before.ends_with(": 0") && after.contains(": 1\n1. “Blue”, code "), "{after}");
    // The list to take one off, too.
    let [before, after] = meanwhile(&host, &["Take off a phone"], &|| connect(&host, 1, "Red"));
    assert!(!before.contains("Red") && after.contains("1. “Red”") && after.contains("2. “Blue”"), "{after}");
    let [_, after] = meanwhile(&host, &[], &|| host.take_off(host.phones()[1].key.id()));
    assert!(!after.contains("Red"), "{after}");
    let [_, after] = meanwhile(&host, &[], &|| assert!(host.stop()));
    assert!(after.contains("Agents are stopped."), "{after}");
    host.go_on().unwrap();
}

/// Of as many phones as there can be, with the widest names, all can be seen and taken off on a small screen.
#[test]
fn sixteen_phones_are_shown_a_few_at_a_time() {
    let host = host("sixteen");
    (0..16).for_each(|n| connect(&host, n, &format!("{n:02}{}", "W".repeat(38))));
    let others = |last| [&["Take off a phone"], &["Show others"; 5][..], &[last]].concat();
    let shown = press(&host, &others("16"));
    assert!(shown[0].contains("“15W") && shown[0].ends_with("and 13 more"), "{shown:?}");
    assert!(shown[6].contains("16. “00W") && shown[7].contains("ends: 15"), "{shown:?}");
    assert!(host.phones().iter().all(|phone| !phone.name.starts_with("00")));
    // After the last ones come the first.
    let shown = press(&host, &others("1"));
    assert!(shown[6].contains("1. “15W") && host.phones().len() == 14, "{shown:?}");
}

#[test]
fn never_ask_me_is_turned_on_after_its_price_and_off_at_once() {
    let host = host("never");
    let shown = press(&host, &["Never ask me", "Don’t"]);
    assert!(shown[1].contains("every program on this PC") && !host.never_asks());
    let shown = press(&host, &["Never ask me", "Never ask me"]);
    assert!(host.never_asks() && shown[2].contains("“Never ask me” is on"), "{shown:?}");
    press(&host, &["Ask me again"]);
    assert!(!host.never_asks());
}

#[test]
fn the_stop_is_there_and_turns_it_off() {
    let host = host("stop");
    let shown =
        press(&host, &["Never ask me", "Never ask me", "Stop agents", "Never ask me", "Never ask me", "OK"]);
    assert!(host.is_stopped() && !host.never_asks(), "{shown:?}");
    assert!(
        shown[3].contains("Agents are stopped.") && shown[5].contains("Let them go on first."),
        "{shown:?}"
    );
    press(&host, &["Let agents go on"]);
    assert!(!host.is_stopped() && !host.never_asks());
}

#[test]
fn connecting_begins_here_and_says_what_comes_next() {
    let shown = press(&host("connect"), &["Connect a phone", "OK"]);
    assert!(shown[0].contains("until thirdhand ends: 0") && shown[1].contains("on your phone now"));
}

#[test]
fn it_says_what_working_from_away_takes_and_costs() {
    let shown = press(&host("away"), &[]);
    for says in [
        "While this PC is locked nothing is done.",
        "display has to be on",
        "Whoever is at your PC can use it then.",
    ] {
        assert!(shown[0].contains(says), "{shown:?}");
    }
}

/// With as many phones as there can be, it all fits as well.
#[test]
fn a_lost_stop_key_is_said_above_the_rest() {
    let host = lacks("lost", Some(LOST));
    (0..16).for_each(|n| connect(&host, n, &format!("{n:02}{}", "W".repeat(38))));
    let shown = press(&host, &[]);
    assert!(shown[0].contains(&format!("Agents can use this PC’s apps.\n{LOST}\n")), "{shown:?}");
}

#[test]
fn how_long_ago_is_said_in_a_word() {
    let said = |hours: u64| since(Duration::from_secs(hours * 3600));
    assert_eq!([said(0), said(1), said(50)], ["within the last hour", "1 h ago", "2 days ago"]);
}

#[test]
fn purepoint_may_answer_after_a_yes_and_no_more_at_once() {
    let (host, callers) = (host("purepoint"), callers("purepoint"));
    let presses = |names: &[&str]| presses(&host, Some(&callers), names);
    let shown = presses(&["Let PurePoint answer", "Don’t Allow"]);
    assert!(shown[1].starts_with(HEADING) && shown[1].contains("“Never ask me”"), "{shown:?}");
    assert_eq!(callers.leave(), Some(Leave::Unasked));
    let shown = presses(&["Let PurePoint answer", "Allow"]);
    assert!(
        !shown[0].contains("PurePoint may answer") && shown[2].contains("PurePoint may answer for you"),
        "{shown:?}"
    );
    assert_eq!(callers.leave(), Some(Leave::Yes));
    let shown = presses(&["Take off PurePoint"]);
    assert!(!shown[1].contains("PurePoint may answer"), "{shown:?}");
    assert_eq!(callers.leave(), Some(Leave::No));
}

/// Also with as many phones as there can be and a lost stop key: `presses` holds the height.
#[test]
fn it_all_fits_with_purepoint_too() {
    let (host, callers) = (lacks("fits", Some(LOST)), callers("fits"));
    (0..16).for_each(|n| connect(&host, n, &format!("{n:02}{}", "W".repeat(38))));
    presses(
        &host,
        Some(&callers),
        &["Let PurePoint answer", "Allow", "Never ask me", "Never ask me", "Take off PurePoint"],
    );
}

/// Where there is no PurePoint nothing is said of it.
#[test]
fn without_purepoint_it_isn_t_named() {
    let shown = press(&host("without"), &[]);
    assert!(!shown[0].contains("PurePoint"), "{shown:?}");
}
