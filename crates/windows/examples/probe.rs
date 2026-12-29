//! Trial: what UI Automation says of a window: whether it is a control, and what is right inside. probe WINDOW TIMES
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::UI::Accessibility::*;
use windows::core::Interface;

fn main() -> windows::core::Result<()> {
    let mut of = std::env::args().skip(1).map(|a| a.parse::<isize>().unwrap());
    let (window, times) = (of.next().unwrap(), of.next().unwrap());
    // SAFETY: ordinary calls on what was made here; a trial.
    unsafe {
        CoIncrementMTAUsage()?;
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        let a = api.cast::<IUIAutomation2>()?;
        a.SetConnectionTimeout(1000)?;
        a.SetTransactionTimeout(1300)?;
        let first = api.CreateCacheRequest()?;
        first.SetTreeFilter(&api.ControlViewCondition()?)?;
        first.SetTreeScope(TreeScope_Children)?;
        for _ in 0..times {
            let began = Instant::now();
            match api.ElementFromHandleBuildCache(HWND(window as *mut _), &first) {
                Err(e) => println!("PROBE no answer at all: {e:?}, {} ms", began.elapsed().as_millis()),
                Ok(e) => {
                    let kids = match e.GetCachedChildren() {
                        Ok(all) => format!("{:?}", all.Length()),
                        Err(e) => format!("none, {:?}", e.code()),
                    };
                    println!(
                        "PROBE children {kids}; a control {:?}; made by {:?}; its pattern {:?}; {} ms",
                        e.CurrentIsControlElement().map(|b| b.as_bool()),
                        e.CurrentFrameworkId(),
                        e.GetCurrentPattern(UIA_ItemContainerPatternId).map(|_| ()),
                        began.elapsed().as_millis()
                    );
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}
