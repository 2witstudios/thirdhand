//! What counts as memory that is lost, by numbers from hosted Macs.
#![allow(clippy::unwrap_used)]

#[path = "mac/heap/steps.rs"]
mod steps;

use steps::{LEAST, MOST, lost};

fn kb(seen: [usize; 10]) -> [usize; 10] {
    seen.map(|n| n * 1024)
}

/// By as many looks in a row as a run takes, and by as few: each such stretch has to say the same.
fn each_says(blocks: &[usize], all: &[usize], a_look: usize) -> bool {
    let stretch = |n| blocks.windows(n).zip(all.windows(n));
    let mut says = (LEAST..=MOST).flat_map(stretch).map(|(blocks, all)| lost(blocks, all, a_look));
    let first = says.next().unwrap();
    assert!(says.all(|s| s == first), "it depends on which looks these are");
    first
}

/// Nothing was found in these two: the first step was taken for a table that grows, and what was left was under the room.
#[test]
fn a_block_lost_each_time_is_found_behind_a_large_first_step() {
    // macOS 15, run 52199672170: 16 bytes lost each time.
    let blocks = kb([2164, 2214, 2220, 2227, 2233, 2230, 2236, 2242, 2248, 2255]);
    assert!(each_says(&blocks, &[0; 10], 400));
    // The same on macOS 26, run 52198864957. Here 16 KB went away again after the first step.
    let blocks = kb([2289, 2360, 2344, 2350, 2356, 2362, 2368, 2375, 2381, 2387]);
    assert!(each_says(&blocks, &[0; 10], 400));
}

#[test]
fn a_table_that_grows_once_or_twice_is_no_loss() {
    // macOS 26, run 52198521034: 1500 reads of Chrome's page.
    let blocks = kb([4012, 4124, 4124, 4124, 4124, 4124, 4124, 4124, 4124, 4113]);
    assert!(!each_says(&blocks, &[0; 10], 150));
    let twice = kb([4012, 4124, 4124, 4124, 4124, 4124, 4348, 4348, 4348, 4348]);
    assert!(!each_says(&twice, &[0; 10], 150));
}

/// The process's memory goes up and down by itself.
#[test]
fn a_page_lost_each_time_is_found_and_what_comes_and_goes_is_not() {
    // macOS 15, run 52198521034: 1500 reads of Chrome's page.
    let all = kb([15089, 15089, 15217, 15217, 15217, 15313, 15329, 15329, 15457, 15457]);
    assert!(!each_says(&[0; 10], &all, 150));
    let pages = |a_look: usize| std::array::from_fn::<_, 10, _>(|n| all[n] + n * a_look * 16 * 1024);
    assert!(each_says(&[0; 10], &pages(6), 6) && each_says(&[0; 10], &pages(150), 150));
}
