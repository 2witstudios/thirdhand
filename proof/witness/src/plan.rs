//! What the person does, decided by a seed so that a failure can be repeated.
use crate::rhythm::KINDS;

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

/// How they type.
pub enum Typing {
    /// Evenly, and between phrases a breath or a real pause.
    Phrases,
    /// As people do who write a text, one of the kinds in `rhythm.rs`. Their pauses are among the letters. The class of the last gap.
    Writer(usize, usize),
}

impl Typing {
    /// A few words, and how long to think after them.
    pub fn some(&mut self, rng: &mut Rng) -> (Task, u64) {
        let Self::Writer(kind, last) = self else { return (phrase(rng), think(rng)) };
        let Task::Type(mut keys) = phrase(rng) else { unreachable!("a phrase is typed") };
        let (follows, gaps) = &KINDS[*kind];
        for (_, gap) in &mut keys {
            let drawn = rng.within(0, 999);
            *last = follows[*last].iter().position(|most| drawn < *most).unwrap_or(0);
            let quarter = rng.within(0, 3) as usize;
            *gap = rng.within(gaps[*last][quarter], gaps[*last][quarter + 1]);
        }
        (Task::Type(keys), 0)
    }

    /// With them often what does more in an app than a letter: Space, Return, Tab, Copy and Paste, much more often than people do.
    pub fn any(&mut self, rng: &mut Rng) -> (Task, u64) {
        match rng.within(0, 5) {
            0 => (Task::Copy, rng.within(150, 700)),
            1 => (Task::Paste, rng.within(150, 700)),
            _ => {
                let (mut task, think) = self.some(rng);
                if let Task::Type(keys) = &mut task {
                    for key in keys.iter_mut().filter(|k| k.0 == ' ') {
                        key.0 = [' ', '\r', '\t'][rng.within(0, 2) as usize];
                    }
                }
                (task, think)
            }
        }
    }
}

/// A round has every kind of task at least once, typing in between, in an order of its own.
pub fn round(rng: &mut Rng, typing: &mut Typing) -> Vec<(Task, u64)> {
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
        all.push(typing.some(rng));
        all.push((task, rng.within(150, 700)));
    }
    all
}

fn phrase(rng: &mut Rng) -> Task {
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
fn think(rng: &mut Rng) -> u64 {
    if rng.within(0, 2) == 0 { rng.within(1200, 2600) } else { rng.within(200, 900) }
}

#[test]
fn a_seed_repeats_and_a_round_has_everything() {
    let round = |seed| round(&mut Rng::new(seed), &mut Typing::Phrases);
    assert_eq!(round(7), round(7));
    assert_ne!(round(7), round(8));
    for seed in 0..500 {
        let all: Vec<Task> = round(seed).into_iter().map(|(t, _)| t).collect();
        let at = |want: fn(&Task) -> bool| all.iter().position(want);
        assert!(at(|t| matches!(t, Task::Copy)) < at(|t| matches!(t, Task::Paste)));
        for kind in [|t: &Task| matches!(t, Task::Click(..)), |t| matches!(t, Task::Drag(..)), |t| matches!(t, Task::Switch(..)), |t| matches!(t, Task::Type(_))] as [fn(&Task) -> bool; 4] {
            assert!(at(kind).is_some());
        }
    }
}

/// The first person of every comparison so far. Who changes them makes older results another person's.
#[test]
fn the_first_person_stays_who_they_are() {
    let first = round(&mut Rng::new(1), &mut Typing::Phrases);
    let Task::Type(keys) = &first[0].0 else { panic!("{first:?}") };
    let gaps: Vec<u64> = keys.iter().map(|k| k.1).collect();
    assert_eq!((gaps, first[0].1), (vec![141, 98, 121, 65, 63, 119, 136, 123, 88, 165, 112, 132, 130, 114, 58, 141, 141, 222], 465));
}

/// How many pauses of a second they make in a minute, by `pauses.py` from the logs: this is what the kinds are told apart by.
#[test]
fn writers_pause_as_people_do() {
    let paused = |kind| {
        let (mut rng, mut typing, mut time, mut pauses) = (Rng::new(1), Typing::Writer(kind, 0), 0, 0);
        while time < 7_200_000 {
            let (Task::Type(keys), 0) = typing.some(&mut rng) else { panic!("a writer thinks as they type") };
            time += keys.iter().map(|k| k.1).sum::<u64>();
            pauses += keys.iter().filter(|k| k.1 >= 1000).count();
        }
        pauses as f64 / (time as f64 / 60_000.0)
    };
    for (kind, people) in [6.31, 8.13, 9.22, 10.52, 13.49].into_iter().enumerate() {
        let ours = paused(kind);
        assert!((ours / people - 1.0).abs() < 0.1, "kind {kind}: {ours:.1} a minute, and people {people}");
    }
}
