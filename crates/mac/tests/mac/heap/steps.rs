//! Whether memory is lost, by how much there was in one look after another.

/// So many looks it takes at most, and at least. In 69 series of ten looks from six runs, any 7 or 8 in a row told what was lost on
/// purpose from what wasn't: 483 stretches, none wrong. Of any 6 in a row one was wrong, of 345.
pub(crate) const MOST: usize = 8;
pub(crate) const LEAST: usize = 7;

/// The smallest block there is.
const SMALLEST: usize = 16;
/// A page, the least that no `malloc` gave.
const PAGE: usize = 16 * 1024;
/// So much a look the blocks have to grow in any case. Where nothing was lost, the middle step was under 1 KB in all 59 series
/// of six runs on macOS 15 and 26, and 0 KB as they were written down. Lost on purpose, 16 bytes made it 6 KB in 10 of 10.
const ROOM: isize = 1024;
/// So much of the process's memory is a loss however often it was done. The most without one was 80 KB, in the first reads of a browser's page.
const PAGES: isize = 200 * 1024;

/// The middle one of the steps from look to look, the smaller of the two if there are two. What is lost each time is in every step. A
/// table that grows makes one or two large ones, and the first look comes with one of about 50 KB; neither moves the middle.
pub(crate) fn middle(seen: &[usize]) -> isize {
    let mut steps: Vec<_> = seen.windows(2).map(|two| two[1].cast_signed() - two[0].cast_signed()).collect();
    steps.sort_unstable();
    steps[(steps.len() - 1) / 2]
}

/// Whether the blocks grew by half of the smallest one for each time it was done, or the process by half of a page.
pub(crate) fn lost(blocks: &[usize], all: &[usize], times_a_look: usize) -> bool {
    let half = |of: usize| (times_a_look * of / 2).cast_signed();
    middle(blocks) >= half(SMALLEST).max(ROOM) || middle(all) >= half(PAGE).min(PAGES)
}
