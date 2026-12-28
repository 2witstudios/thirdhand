//! For a trial only: where the person's next letters go after a step of ours in the same browser, in three cases that no refusal covers.
//! They come back to the browser from another app; they are in the very window that we work in; and a button whose page moves the cursor.

use objc2_application_services::AXUIElement;

use super::*;

const E: u16 = 14;

/// How many of their letters each of the two pages has been told of, and those that came into our field.
fn counted() -> [usize; 3] {
    let count = |of: &str| told().iter().filter(|t| t.starts_with(of)).count();
    [count("theirs key e "), count("ours key e "), count("ours key e in City")]
}

fn letters(many: usize) {
    for _ in 0..many {
        key(E, CGEventFlags::empty());
        pause(40);
    }
}

/// What the browser says of its window with the keyboard.
fn in_use(pid: u32) -> String {
    // SAFETY: a number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    let window = placed::ask(&app, "AXFocusedWindow");
    let title = window.and_then(|w| placed::ask(w.downcast_ref::<AXUIElement>()?, "AXTitle"));
    title
        .and_then(|t| t.downcast_ref::<objc2_core_foundation::CFString>().map(ToString::to_string))
        .unwrap_or_default()
}

/// Command-Tab, or the browser called forward as a click in the Dock does.
fn comes_back(app: &str, how: &str) {
    if how == "Dock" {
        assert!(Command::new("open").args(["-a", app]).status().unwrap().success());
        return;
    }
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = |code, down, flags| {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(50);
    };
    event(55, true, CGEventFlags::MaskCommand);
    event(48, true, CGEventFlags::MaskCommand);
    event(48, false, CGEventFlags::MaskCommand);
    event(55, false, CGEventFlags::empty());
}

/// `at` are the middles of our window and of theirs.
pub(crate) fn measured(app: &str, engine: &Engine, at: [CGPoint; 2]) {
    let pid = form::wait("the browser", form::front);
    let step = |step: &Value| format!("{:?}", engine.act(&call(), app, &json!([step])).receipts);
    let steps = [
        json!({"do": "type", "target": "City", "text": "Oslo"}),
        json!({"do": "click", "target": "City"}),
        json!({"do": "click", "target": "Seek"}),
    ];

    // 4. The agent itself brings it forward and then types, with their window or ours the one that was used last.
    for (last, place) in [("theirs", at[1]), ("ours", at[0])] {
        for n in 0..3 {
            click(place);
            pause(300);
            ended::finder();
            pause(1200);
            let steps =
                json!([{"do": "front"}, {"do": "type", "target": "City", "text": format!("Oslo {n}")}]);
            let said = engine.act(&call(), app, &steps).receipts;
            println!(
                "MOVES 4 {app}, {last} used last, {n}: now {:?}, in front {:?}, {said:?}",
                in_use(pid),
                form::front() == Some(pid)
            );
            pause(1500);
        }
    }

    // 1. They were in the other window, are in another app now, and come back. Without a step of ours it has to be right.
    let nothing = [json!(null)];
    for does in nothing.iter().chain(&steps) {
        for how in ["Command-Tab", "Dock"] {
            for n in 0..3 {
                click(at[1]);
                pause(300);
                let had = counted();
                letters(3);
                pause(300);
                assert_eq!(counted()[0], had[0] + 3, "their letters don't reach their window");
                ended::finder();
                pause(1200);
                let said = if does.is_null() { "nothing done".into() } else { step(does) };
                // Sooner than that an app that comes forward counts as brought by our step.
                pause(1500);
                let behind = in_use(pid);
                comes_back(app, how);
                pause(1200);
                let front = form::front() == Some(pid);
                let had = counted();
                letters(5);
                pause(500);
                let now = counted();
                println!(
                    "MOVES 1 {app}, {does}, {how}, {n}: in front {front}, window behind {behind:?}, now {:?}, of 5 letters {} in theirs, {} in ours, {said}",
                    in_use(pid),
                    now[0] - had[0],
                    now[1] - had[1]
                );
            }
        }
    }

    // 2. They are in the very window that we work in, in the address bar or in another field, and pause or don't.
    for place in ["the address bar", "Note"] {
        for pauses in [true, false] {
            for does in &steps {
                for n in 0..3 {
                    click(at[0]);
                    pause(300);
                    key(37, CGEventFlags::MaskCommand);
                    pause(300);
                    if place == "Note" {
                        // The page has the cursor in it by its own word, which no step of ours is.
                        key(53, CGEventFlags::empty());
                        let run = format!(
                            "{:?}",
                            engine.act(&call(), app, &json!([{"do": "click", "target": "Aside"}])).receipts
                        );
                        pause(500);
                        assert!(run.contains("Sent") || run.contains("Confirmed"), "{run}");
                    }
                    let had = counted();
                    letters(3);
                    pause(if pauses { 1300 } else { 0 });
                    let mid = counted();
                    let (said, sent) = std::thread::scope(|all| {
                        let out = all.spawn(|| step(does));
                        let mut sent = 0;
                        while !pauses && !out.is_finished() && sent < 400 {
                            letters(1);
                            sent += 1;
                        }
                        (out.join().unwrap(), sent)
                    });
                    pause(if pauses { 300 } else { 0 });
                    letters(5);
                    pause(500);
                    let now = counted();
                    println!(
                        "MOVES 2 {app}, they are in {place}, {}, {does}, {n}: before it {} of 3 in the page, {} in City; then of {} letters {} in the page, {} in City, {said}",
                        if pauses { "they pause" } else { "they go on" },
                        mid[1] - had[1],
                        mid[2] - had[2],
                        sent + 5,
                        now[1] - mid[1],
                        now[2] - mid[2]
                    );
                }
            }
        }
    }

    // 3. In the other window, while our click has the page itself move the cursor.
    for target in ["Seek", "Asks", "Town"] {
        for n in 0..3 {
            click(at[1]);
            pause(1200);
            let had = counted();
            let does = json!({"do": "click", "target": target});
            let said = step(&does);
            letters(10);
            pause(500);
            let now = counted();
            println!(
                "MOVES 3 {app}, a click on {target}, {n}: of 10 letters {} in theirs, {} in ours, {said}",
                now[0] - had[0],
                now[1] - had[1]
            );
            engine.act(&call(), app, &json!([{"do": "click", "target": "Shut"}]));
        }
    }
}
