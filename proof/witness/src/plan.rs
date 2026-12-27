//! What the person does, decided by a seed so that a failure can be repeated.

/// One thing to do, and how long to think afterwards, in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// Letters, each with the pause before it.
    Type(Vec<(char, u64)>),
    Click(i32, i32),
    Drag((i32, i32), (i32, i32)),
    Copy,
    Paste,
    /// Go to the other window, by clicking in it.
    Switch(i32, i32),
}

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn within(&mut self, from: u64, to: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        from + (self.0 >> 16) % (to - from + 1)
    }
}

/// The inside of each window, in points.
pub const SIZE: (i32, i32) = (320, 200);
/// Where the left app's notes lie: beneath both windows, and lower down, where a part of them shows.
pub const NOTES: (i32, i32) = (240, 220);
const WORDS: [&str; 12] = ["the", "quick", "brown", "fox", "jumps", "over", "a", "lazy", "dog", "while", "someone", "works"];

/// A round has every kind of task at least once, typing in between, in an order of its own.
pub fn round(rng: &mut Rng) -> Vec<(Task, u64)> {
    let spot = |rng: &mut Rng| (rng.within(20, SIZE.0 as u64 - 20) as i32, rng.within(20, SIZE.1 as u64 - 20) as i32);
    let (click, from, to, there) = (spot(rng), spot(rng), spot(rng), spot(rng));
    let mut others = vec![Task::Click(click.0, click.1), Task::Drag(from, to), Task::Switch(there.0, there.1), Task::Paste];
    for i in (1..others.len()).rev() {
        others.swap(i, rng.within(0, i as u64) as usize);
    }
    // There must be something to paste.
    let paste = others.iter().position(|t| *t == Task::Paste).unwrap_or(0);
    others.insert(rng.within(0, paste as u64) as usize, Task::Copy);
    let mut all = Vec::new();
    for task in others {
        all.push((phrase(rng), think(rng)));
        all.push((task, rng.within(150, 700)));
    }
    all
}

pub fn phrase(rng: &mut Rng) -> Task {
    let mut keys = Vec::new();
    for _ in 0..rng.within(2, 4) {
        for c in WORDS[rng.within(0, WORDS.len() as u64 - 1) as usize].chars() {
            keys.push((c, rng.within(45, 150)));
        }
        keys.push((' ', rng.within(60, 260)));
    }
    Task::Type(keys)
}

/// Mostly a short breath, sometimes a real pause.
pub fn think(rng: &mut Rng) -> u64 {
    if rng.within(0, 2) == 0 { rng.within(1200, 2600) } else { rng.within(200, 900) }
}

#[test]
fn a_seed_repeats_and_a_round_has_everything() {
    assert_eq!(round(&mut Rng::new(7)), round(&mut Rng::new(7)));
    assert_ne!(round(&mut Rng::new(7)), round(&mut Rng::new(8)));
    for seed in 0..500 {
        let all: Vec<Task> = round(&mut Rng::new(seed)).into_iter().map(|(t, _)| t).collect();
        let at = |want: fn(&Task) -> bool| all.iter().position(want);
        assert!(at(|t| matches!(t, Task::Copy)) < at(|t| matches!(t, Task::Paste)));
        for kind in [|t: &Task| matches!(t, Task::Click(..)), |t| matches!(t, Task::Drag(..)), |t| matches!(t, Task::Switch(..)), |t| matches!(t, Task::Type(_))] as [fn(&Task) -> bool; 4] {
            assert!(at(kind).is_some());
        }
    }
}
