//! What counts as memory that is lost, by numbers from hosted Macs.

#[path = "mac/heap/steps.rs"]
mod steps;

use steps::lost;

fn kb(seen: [usize; 10]) -> [usize; 10] {
    seen.map(|n| n * 1024)
}

/// Nothing was found in these two: the first step was taken for a table that grows, and what was left was under the room.
#[test]
fn a_block_lost_each_time_is_found_behind_a_large_first_step() {
    // macOS 15, run 52199672170: 16 bytes lost each time.
    let blocks = kb([2164, 2214, 2220, 2227, 2233, 2230, 2236, 2242, 2248, 2255]);
    assert!(lost(&blocks, &[0; 10], 400));
    // The same on macOS 26, run 52198864957. Here 16 KB went away again after the first step.
    let blocks = kb([2289, 2360, 2344, 2350, 2356, 2362, 2368, 2375, 2381, 2387]);
    assert!(lost(&blocks, &[0; 10], 400));
}

#[test]
fn a_table_that_grows_once_or_twice_is_no_loss() {
    // macOS 26, run 52198521034: 1500 reads of Chrome's page.
    let blocks = kb([4012, 4124, 4124, 4124, 4124, 4124, 4124, 4124, 4124, 4113]);
    assert!(!lost(&blocks, &[0; 10], 150));
    let twice = kb([4012, 4124, 4124, 4124, 4124, 4124, 4348, 4348, 4348, 4348]);
    assert!(!lost(&twice, &[0; 10], 150));
}

/// The process's memory goes up and down by itself.
#[test]
fn a_page_lost_each_time_is_found_and_what_comes_and_goes_is_not() {
    // macOS 15, run 52198521034: 1500 reads of Chrome's page.
    let all = kb([15089, 15089, 15217, 15217, 15217, 15313, 15329, 15329, 15457, 15457]);
    assert!(!lost(&[0; 10], &all, 150));
    let pages = |a_look: usize| std::array::from_fn::<_, 10, _>(|n| all[n] + n * a_look * 16 * 1024);
    assert!(lost(&[0; 10], &pages(6), 6) && lost(&[0; 10], &pages(150), 150));
}
