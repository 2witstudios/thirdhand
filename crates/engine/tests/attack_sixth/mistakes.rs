//! A mistake that costs time.

use std::time::Instant;

use super::*;

/// HOSTILE. One text of a page can hold any number of sums, and `amounts` looks for each among all found
/// before it. In a build for tests 20,000 sums, 130 KB of text, took 41 seconds for one judgement, which can't
/// be broken off. Sixteen times the text should take about sixteen times as long, and took 256 times. The limit
/// is far from both. Other tests run beside this one and only ever make it slower, so the fastest of five counts, and the
/// two take turns.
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
    let all = [(); 5].map(|()| (took(1_500), took(24_000)));
    let (few, many) =
        (all.map(|t| t.0).into_iter().min().unwrap(), all.map(|t| t.1).into_iter().min().unwrap());
    println!("1,500 sums: {few:?}, 24,000 sums: {many:?}");
    assert!(many < few * 80, "1,500 sums took {few:?}, and 24,000 took {many:?}");
}
