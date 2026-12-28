//! For a trial only: where a key sent to a browser from behind lands, by the page's own events, with the cursor in the address bar or
//! with two windows whose pages each have a field chosen, and what the browser names then. Each line begins with LANDS.

use super::*;

/// How long the text is in what the browser says has the cursor. Only its length is written down.
fn long(app: &AXUIElement) -> Option<usize> {
    let el = placed::ask(app, "AXFocusedUIElement")?;
    let value = placed::ask(el.downcast_ref::<AXUIElement>()?, "AXValue")?;
    Some(value.downcast_ref::<CFString>()?.to_string().chars().count())
}

/// As the hands send one, and nothing else. A small a.
fn sent(pid: i32) {
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::post_to_pid(pid, event.as_deref());
    }
}

struct Browser {
    name: &'static str,
    pid: u32,
    other: u64,
    engine: Engine,
}

impl Browser {
    fn keys() -> Vec<String> {
        super::super::told().into_iter().filter(|t| t.contains(" key ")).collect()
    }

    fn behind(&self) {
        assert!(mac_hands::quirks::bring_without_windows(self.other));
        form::wait("the other app in front", || (front::now().app == Some(self.other)).then_some(()));
        // Longer than what still counts as the person's while a step begins.
        pause(2500);
    }

    /// Does it, and says what the browser names before and after, which page was told of a key, and how the text there grew.
    fn lands(&self, what: &str, does: impl FnOnce() -> String) {
        // SAFETY: a number.
        let app = unsafe { AXUIElement::new_application(self.pid as i32) };
        let (named, had, length) = (cursor(&app), Self::keys().len(), long(&app));
        let said = does();
        pause(800);
        println!(
            "LANDS {}, {what}: named {named}, in front {}, the pages were told {:?}, the text there {length:?} long and then {:?}, afterwards named {}. {said}",
            self.name,
            front::now().app == Some(self.pid.into()),
            Self::keys().split_off(had),
            long(&app),
            cursor(&app),
        );
    }

    fn raw(&self, what: &str) {
        self.lands(&format!("{what}, a key alone"), || {
            sent(self.pid as i32);
            String::new()
        });
    }

    /// By the engine and the hands: the field in the window with this page is chosen, and then a key is pressed.
    fn by_us(&self, what: &str, page: &str) {
        let look = self.engine.look(&call(), Some(self.name), None, None).text;
        let lines = look.lines().skip_while(|l| !(l.contains("window \"") && l.contains(page)));
        let field = lines.clone().find(|l| l.contains("\"Mine\"")).and_then(ours::number_of);
        let Some(field) = field else {
            return println!("LANDS {}, {what}: no field of {page} in the look", self.name);
        };
        let act = |step: Value| format!("{:?}", self.engine.act(&call(), self.name, &json!([step])).receipts);
        self.lands(&format!("{what}, we choose the field of {page}"), || {
            act(json!({"do": "click", "target": field}))
        });
        self.raw(&format!("{what}, the field of {page} chosen"));
        self.lands(&format!("{what}, the field of {page} chosen, a key by a step"), || {
            act(json!({"do": "press", "target": "z"}))
        });
    }
}

pub(super) fn measured(port: u16, other: u64) {
    for name in ["Google Chrome", "Safari"] {
        let done = std::panic::catch_unwind(|| one(name, port, other));
        println!("LANDS {name}: measured {}", done.is_ok());
        let _ = Command::new("pkill").args(["-x", name]).status();
    }
}

fn one(name: &'static str, port: u16, other: u64) {
    let _ = Command::new("pkill").args(["-x", name]).status();
    pause(3000);
    assert!(Command::new("open").args(["-a", name]).status().unwrap().success());
    pause(6000);
    let opens = |page: &str| {
        TOLD.lock().unwrap().clear();
        let page_at = format!("http://127.0.0.1:{port}/theirs?{page}");
        assert!(Command::new("open").args(["-a", name, &page_at]).status().unwrap().success());
        comes(&format!("theirs{page}"));
        pause(2000);
    };
    opens("1");
    let pid = form::wait("the browser in front", form::front);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let it = Browser { name, pid, other, engine };
    // Its pages are told only once someone asks for them.
    it.engine.look(&call(), Some(name), None, None);
    it.lands("the page's field has the cursor, in front, the person's key", || {
        key(14, CGEventFlags::empty());
        String::new()
    });
    it.behind();
    it.raw("the page's field has the cursor");

    // They go to the address bar, with the field in the page chosen before.
    assert!(mac_hands::quirks::bring_without_windows(pid.into()));
    form::wait("the browser in front", || (form::front() == Some(pid)).then_some(()));
    pause(500);
    key(37, CGEventFlags::MaskCommand);
    pause(700);
    it.behind();
    it.raw("the address bar has the cursor");
    it.by_us("the address bar had the cursor", "Theirs");

    // Two windows, and a field has the cursor in each.
    assert!(mac_hands::quirks::bring_without_windows(pid.into()));
    form::wait("the browser in front", || (form::front() == Some(pid)).then_some(()));
    pause(500);
    key(45, CGEventFlags::MaskCommand);
    pause(2000);
    opens("2");
    it.behind();
    it.raw("two windows, the second in use");
    for page in ["Theirs1", "Theirs2"] {
        it.by_us("two windows", page);
    }
    placed::in_use(pid, "Theirs1");
    pause(700);
    it.raw("two windows, the first made the one in use from behind");
}
