//! A trial only: what a look got of a page, and what the same process and a new client of UI Automation get at the same time.
use std::sync::Mutex;
use std::time::Duration;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::*;

use crate::uia::{self, Element};
use crate::{clock, lock, read};

static LAST: Mutex<(String, Option<engine::hands::Moment>, u8)> = Mutex::new((String::new(), None, 0));

/// Which questions are asked of a frame's beginning.
pub(crate) fn asks(what: &str) -> bool {
    std::env::var("TRIAL_ASKS").map_or(true, |s| s == "all" || s.split(',').any(|s| s == what))
}

fn cached(e: &Element, deep: usize, all: &mut Vec<String>) {
    let n = e.number_in_system();
    if n.len() == 6 {
        all.push(format!("{}{}:{:?}", ">".repeat(deep), read::sort(e).0, &n[3..]));
    }
    for kid in e.kids() {
        cached(&kid, deep + 1, all);
    }
}

fn live(api: &IUIAutomation, handle: isize, raw: bool) -> String {
    let all = || unsafe {
        let top = api.ElementFromHandle(crate::desk::at(handle))?;
        let what = if raw { api.CreateTrueCondition()? } else { api.ControlViewCondition()? };
        let all = top.FindAll(TreeScope_Subtree, &what)?;
        let one = |i| {
            let e = all.GetElement(i).ok()?;
            let (sort, id, control) = (e.CurrentControlType().ok()?.0, e.CurrentAutomationId().ok()?, e.CurrentIsControlElement().ok()?);
            let n = Element::from(e).number_in_system();
            (n.len() == 6).then(|| format!("{sort}:{id}:{:?}{}", &n[3..], if control.as_bool() { "" } else { " raw only" }))
        };
        Ok::<_, windows::core::Error>((0..all.Length()?).filter_map(one).collect::<Vec<_>>().join(" "))
    };
    all().unwrap_or_else(|e| e.to_string())
}

pub(crate) fn dump(root: &Element, handle: isize) {
    if !crate::desk::class(handle).starts_with("Chrome_WidgetWin") {
        return;
    }
    let mut all = Vec::new();
    cached(root, 0, &mut all);
    let has = all.iter().any(|l| l.contains("50030") && l.contains("[0, 0,"));
    let said = all.join(" ");
    let mut last = lock(&LAST);
    let began = *last.1.get_or_insert_with(clock::now);
    if last.0 != said {
        clock::trace(&format!("DUMP cached, pdf {has}: {said}"));
        last.0 = said;
    }
    let past = clock::now().since(began);
    if has || past < Duration::from_secs(6) || last.2 > 0 && past < Duration::from_secs(8) || last.2 > 1 {
        return;
    }
    last.2 += 1;
    drop(last);
    let Ok(old) = uia::uia() else { return };
    clock::trace(&format!("DUMP same client, control view: {}", live(&old.api, handle, false)));
    clock::trace(&format!("DUMP same client, all: {}", live(&old.api, handle, true)));
    // SAFETY: an ordinary call.
    if let Ok(new) = unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) } {
        clock::trace(&format!("DUMP new client, control view: {}", live(&new, handle, false)));
        clock::trace(&format!("DUMP new client, all: {}", live(&new, handle, true)));
    }
}
