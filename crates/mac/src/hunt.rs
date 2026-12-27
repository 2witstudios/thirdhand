//! Throwaway: which part of a read leaves something behind.
use super::*;
use ax::{El, Names};
use std::time::Duration;

/// Each part alone.
pub fn hunt(pid: u32, grow: &mut dyn FnMut(&str, usize, &mut dyn FnMut())) {
    let p = pid as i32;
    let soon = || clock::now() + Duration::from_secs(1);
    let pool = |f: &mut dyn FnMut()| objc2::rc::autoreleasepool(|_| f());
    grow("runs", 4000, &mut || { front::runs(p); });
    grow("runs, pool", 4000, &mut || pool(&mut || { front::runs(p); }));
    let top = Names::new(&["AXFocusedWindow", "AXWindows", "AXFocusedUIElement"]);
    let app = El::app(p);
    grow("get", 3000, &mut || { let _ = app.get("AXRole", soon()); });
    grow("get, pool", 3000, &mut || pool(&mut || { let _ = app.get("AXRole", soon()); }));
    grow("ask top", 3000, &mut || { let _ = app.ask(&top, soon()); });
    grow("ask top, pool", 3000, &mut || pool(&mut || { let _ = app.ask(&top, soon()); }));
    let facts = Names::new(&asking::FACTS);
    let w = app.get("AXFocusedWindow", soon()).ok().and_then(|v| v.element())
        .or_else(|| app.get("AXWindows", soon()).ok().and_then(|v| v.elements().into_iter().next())).unwrap();
    grow("ask window", 3000, &mut || { let _ = w.ask(&facts, soon()); });
    grow("ask whole", 2000, &mut || drop(w.ask_whole(&facts, soon())));
    grow("ask whole, pool", 2000, &mut || pool(&mut || drop(w.ask_whole(&facts, soon()))));
    grow("ask whole, thread", 2000, &mut || {
        let (w, facts) = (w.clone(), Names::new(&asking::FACTS));
        std::thread::spawn(move || { let w = w; drop(w.ask_whole(&facts, soon())) }).join().ok();
    });
    grow("get, thread", 2000, &mut || {
        let app = app.clone();
        std::thread::spawn(move || { let app = app; let _ = app.get("AXRole", soon()); }).join().ok();
    });
    grow("runs, thread", 2000, &mut || { std::thread::spawn(move || { front::runs(p); }).join().ok(); });
    let mut s = Session::new(p, "x");
    let _ = s.read(Scope::Whole, soon());
    grow("listen", 3000, &mut || s.listen(soon()));
    grow("read", 2000, &mut || { let _ = s.read(Scope::Whole, soon()); });
    grow("read, pool", 2000, &mut || pool(&mut || { let _ = s.read(Scope::Whole, soon()); }));
}
