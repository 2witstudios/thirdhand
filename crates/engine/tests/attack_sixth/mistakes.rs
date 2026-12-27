//! A mistake that costs time.

use std::time::Instant;

use super::*;

/// HOSTILE. One text of a page can hold any number of sums, and `amounts` looks for each among all found
/// before it. Four times the text should take about four times as long. It takes sixteen times and more. In a
/// build for tests 20,000 sums, 130 KB of text, took 41 seconds for one judgement, which can't be broken off.
#[test]
fn many_sums_in_one_text_take_the_square_of_the_time() {
    let took = |sums: u32| {
        let said: String = (0..sums).map(|i| format!("${i} ")).collect();
        let help = page(c(3, Role::Button, "Help"));
        let all = view(vec![page(text(2, &said)), help.clone()]);
        let began = Instant::now();
        let _ = judge(Kind::Browser, &Caller::default(), Action::Press(help), &all);
        began.elapsed()
    };
    let (few, many) = (took(1_500), took(6_000));
    println!("1,500 sums: {few:?}, 6,000 sums: {many:?}");
    assert!(many < few * 8, "1,500 sums took {few:?}, and 6,000 took {many:?}");
}
