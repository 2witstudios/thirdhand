// How exact a wait on a condition is. A probe for a hosted Mac: opens nothing.
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
unsafe extern "C" { fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32; fn qos_class_self() -> u32; }
fn row(what: &str, wait: &dyn Fn(Duration)) {
    for ms in [15u64, 20, 100] {
        let mut took: Vec<f64> = (0..40).map(|_| { let from = Instant::now(); wait(Duration::from_millis(ms)); from.elapsed().as_secs_f64() * 1000.0 }).collect();
        took.sort_by(f64::total_cmp);
        println!("{what}: {ms} ms took {:.1} / {:.1} / {:.1} (least, middle, most)", took[0], took[20], took[39]);
    }
}
fn main() {
    let how = std::env::args().nth(1).unwrap_or_default();
    let (lock, bell) = (Mutex::new(()), Condvar::new());
    let cond = |d: Duration| { let mut left = lock.lock().unwrap(); let end = Instant::now() + d; loop { let l = end.saturating_duration_since(Instant::now()); if l.is_zero() { break } left = bell.wait_timeout(left, l).unwrap().0; } };
    println!("{how}: class {:#x}", unsafe { qos_class_self() });
    row(&format!("{how}, as it is"), &cond);
    std::thread::scope(|s| { s.spawn(|| { println!("{how}: a new thread's class {:#x}", unsafe { qos_class_self() }); }); });
    for (name, class) in [("user-interactive", 0x21), ("user-initiated", 0x19), ("default", 0x15)] {
        let lock = Mutex::new(()); let bell = Condvar::new();
        let said = unsafe { pthread_set_qos_class_self_np(class, 0) };
        let cond = |d: Duration| { let mut left = lock.lock().unwrap(); let end = Instant::now() + d; loop { let l = end.saturating_duration_since(Instant::now()); if l.is_zero() { break } left = bell.wait_timeout(left, l).unwrap().0; } };
        row(&format!("{how}, {name} ({said})"), &cond);
    }
    println!("{how}: over");
}
