//! Never merged: what each call spends its time on. A line for each span: depth, from, to (ms), what.
use std::cell::Cell;
use std::io::Write;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
static OUT: Mutex<String> = Mutex::new(String::new());
thread_local! { static DEPTH: Cell<u32> = const { Cell::new(0) }; }

pub struct Span { what: String, from: f64, depth: u32 }
pub fn span(what: impl Into<String>) -> Span {
    let depth = DEPTH.get(); DEPTH.set(depth + 1);
    Span { what: what.into(), from: BEGAN.elapsed().as_secs_f64() * 1e3, depth }
}
impl Drop for Span {
    fn drop(&mut self) {
        DEPTH.set(self.depth);
        let mut out = OUT.lock().unwrap();
        out.push_str(&format!("{}\t{:.2}\t{:.2}\t{}\n", self.depth, self.from, BEGAN.elapsed().as_secs_f64() * 1e3, self.what.replace(['\n', '\t'], " ")));
        if self.depth == 0 && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("thirdhand-timing.txt")) {
            let _ = f.write_all(out.as_bytes()); out.clear();
        }
    }
}
