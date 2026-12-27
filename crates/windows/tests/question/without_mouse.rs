//! The question without a mouse. A hosted machine has no real keyboard, so what a person's keys do can't be
//! shown here. What is shown: the way there, what a screen reader gets, and that made-up keys answer nothing.

use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BSTR, Interface, Ref, Result, implement, w};

use super::{Program, folder, in_front, key, keys, pause, window};

/// The keys that lead to a question, some of them only down or only up.
fn way(up: bool, down: bool) {
    let all = [VK_CONTROL, VK_SHIFT, VK_F11];
    let one = |key: VIRTUAL_KEY, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } },
    };
    let mut sent = Vec::new();
    if down {
        sent.extend(all.map(|k| one(k, KEYBD_EVENT_FLAGS(0))));
    }
    if up {
        sent.extend(all.iter().rev().map(|k| one(*k, KEYEVENTF_KEYUP)));
    }
    // SAFETY: passed with its size.
    unsafe { SendInput(&sent, size_of::<INPUT>() as i32) };
}

fn front() -> HWND {
    // SAFETY: takes nothing.
    unsafe { GetForegroundWindow() }
}

/// Another program presses the keys for the person, and then everything that could answer.
pub(crate) fn led_there(h: HWND) {
    way(true, true);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while front() != h && std::time::Instant::now() < end {
        pause(5);
    }
    println!("     the keys brought the question to the front: {}", front() == h);
    pause(800);
    keys(h);
    // Posted, for a window that only looks at what the message says.
    for (m, k) in [(WM_HOTKEY, 2), (WM_KEYUP, VK_F11.0), (WM_KEYDOWN, VK_TAB.0), (WM_KEYDOWN, VK_SPACE.0)] {
        // SAFETY: numbers only.
        let _ = unsafe { PostMessageW(Some(h), m, WPARAM(k.into()), LPARAM(1)) };
    }
    keys(h);
}

#[test]
#[ignore = "takes the mouse and the keyboard"]
fn the_focus_goes_back_if_no_person_brought_it() {
    let folder = folder("back");
    let someone = Program::start(&folder, "Someone.exe", "front");
    let theirs = window("ContractForm", Some("Someone's app"));
    in_front(theirs);
    let asker = Program::start(&folder, "thirdhand.exe", "ask");
    let h = window("thirdhand question", None);
    pause(300);
    assert!(front() == theirs, "it took the front by itself");
    way(true, true);
    let began = std::time::Instant::now();
    let (mut there, mut back) = (None, None);
    while began.elapsed().as_secs() < 6 && back.is_none() {
        let now = began.elapsed().as_millis();
        match front() {
            f if f == h => _ = there.get_or_insert(now),
            f if f == theirs && there.is_some() => back = Some(now),
            _ => {}
        }
        pause(2);
    }
    println!("in front after {there:?} ms, back in the person's app after {back:?} ms");
    let back = back.unwrap();
    assert!(there.is_some_and(|there| there < 1000) && back < 3000);
    // And what is typed next arrives there.
    let before = someone.wrote().lines().filter(|l| l.starts_with("key")).count();
    (0..10).for_each(|_| {
        key(VK_A, None);
        pause(20);
    });
    pause(500);
    let after = someone.wrote().lines().filter(|l| l.starts_with("key")).count();
    assert_eq!((after - before, asker.wrote().as_str()), (10, ""));
}

/// The question counts keys only once the last of those that led to it has been let go in its window.
/// That works only if Windows sends it there.
#[test]
#[ignore = "takes the mouse and the keyboard"]
fn the_last_key_is_let_go_where_it_led() {
    // SAFETY: a window and keys of this thread's own; the message lives here.
    let (up, source) = unsafe {
        let style = WS_POPUP | WS_VISIBLE;
        let own = CreateWindowExW(
            WS_EX_NOACTIVATE,
            w!("STATIC"),
            None,
            style,
            0,
            0,
            50,
            50,
            None,
            None,
            None,
            None,
        );
        let own = own.unwrap();
        RegisterHotKey(None, 2, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_F11.0.into()).unwrap();
        SetTimer(Some(own), 1, 3000, None);
        std::thread::spawn(|| {
            pause(200);
            way(false, true);
            // Quicker than most people.
            pause(60);
            way(true, false);
        });
        let (mut m, mut up, mut source) = (MSG::default(), false, INPUT_MESSAGE_SOURCE::default());
        while !up && GetMessageW(&mut m, None, 0, 0).0 > 0 && m.message != WM_TIMER {
            if m.message == WM_HOTKEY {
                let _ = (SetForegroundWindow(own), SetFocus(Some(own)));
            }
            up = m.hwnd == own && m.message == WM_KEYUP && m.wParam.0 == usize::from(VK_F11.0);
            if up {
                let _ = GetCurrentInputMessageSource(&mut source);
            }
        }
        let _ = (UnregisterHotKey(None, 2), DestroyWindow(own));
        (up, source)
    };
    println!("the last key was let go in the window it led to: {up}, from {source:?}");
    assert!(up && source.deviceType == IMDT_KEYBOARD && source.originId == IMO_INJECTED);
}

type Heard = Arc<Mutex<Vec<String>>>;

#[implement(IUIAutomationNotificationEventHandler, IUIAutomationEventHandler)]
struct Ears(Heard);

impl IUIAutomationNotificationEventHandler_Impl for Ears_Impl {
    fn HandleNotificationEvent(
        &self,
        _: Ref<'_, IUIAutomationElement>,
        _: NotificationKind,
        _: NotificationProcessing,
        text: &BSTR,
        _: &BSTR,
    ) -> Result<()> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
}

impl IUIAutomationEventHandler_Impl for Ears_Impl {
    fn HandleAutomationEvent(&self, from: Ref<'_, IUIAutomationElement>, _: UIA_EVENT_ID) -> Result<()> {
        // SAFETY: an ordinary call.
        let name = from.as_ref().and_then(|e| unsafe { e.CurrentName() }.ok()).unwrap_or_default();
        self.0.lock().unwrap().push(format!("alert: {name}"));
        Ok(())
    }
}

#[test]
#[ignore = "takes the mouse and the keyboard"]
fn a_screen_reader_hears_it_and_reads_it_all() {
    let folder = folder("heard");
    let heard = Heard::default();
    // SAFETY: ordinary calls.
    unsafe {
        let _ = CoIncrementMTAUsage();
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let root = api.GetRootElement().unwrap();
        let ears: IUIAutomationNotificationEventHandler = Ears(Arc::clone(&heard)).into();
        let newer: IUIAutomation5 = api.cast().unwrap();
        newer.AddNotificationEventHandler(&root, TreeScope_Subtree, None, &ears).unwrap();
        let ears: IUIAutomationEventHandler = ears.cast().unwrap();
        api.AddAutomationEventHandler(UIA_SystemAlertEventId, &root, TreeScope_Subtree, None, &ears).unwrap();
        let asker = Program::start(&folder, "thirdhand.exe", "ask-until");
        let h = window("thirdhand question", None);
        pause(1500);
        let said = heard.lock().unwrap().clone();
        println!("heard: {said:#?}");
        assert!(front() != h);
        let question = api.ElementFromHandle(h).unwrap();
        let name = question.CurrentName().unwrap().to_string();
        assert!(name.contains("Let an agent do this in Mail?") && name.contains("12 hours"), "{name}");
        let button =
            api.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_ButtonControlTypeId.0.into());
        let buttons = question.FindAll(TreeScope_Descendants, &button.unwrap()).unwrap();
        let all: Vec<_> = (0..buttons.Length().unwrap()).map(|n| buttons.GetElement(n).unwrap()).collect();
        let names: Vec<_> = all.iter().map(|b| b.CurrentName().unwrap().to_string()).collect();
        assert_eq!(names, ["Don’t allow", "Allow once", "Allow until it closes"]);
        for b in &all {
            let press: IUIAutomationInvokePattern = b.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
            assert!(press.Invoke().is_err(), "it says that it was pressed");
            let _ = b.SetFocus();
            assert!(!b.CurrentHasKeyboardFocus().unwrap().as_bool(), "a program moved the focus");
        }
        pause(500);
        let said = heard.lock().unwrap().clone();
        println!("heard in all: {said:#?}");
        assert!(said.iter().any(|s| s.contains("Mail") && s.contains("Press Ctrl+Shift+F11")));
        assert!(said.iter().any(|s| s.starts_with("alert: ") && s.contains("Mail")));
        assert!(said.iter().any(|s| s.contains("press Space")), "{said:?}");
        assert!(asker.wrote().is_empty() && IsWindow(Some(h)).as_bool());
        // The first answer has the focus once the keys have led there.
        way(true, true);
        pause(500);
        assert_eq!(
            (front() == h, api.GetFocusedElement().unwrap().CurrentName().unwrap()),
            (true, "Don’t allow".into())
        );
    }
}
