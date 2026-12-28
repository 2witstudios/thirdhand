use engine::receipt::{Evidence, Receipt};

fn main() {
    let _ = Receipt::Confirmed(Evidence { words: "It holds that text.", at: Default::default(), proves: None, sure: true });
}
