use super::*;

/// Counts up, so that each drawing is another.
struct Counts(std::cell::Cell<u8>);

impl Crypto for Counts {
    fn random(&self) -> Option<[u8; 32]> {
        self.0.set(self.0.get().wrapping_add(1));
        Some(std::array::from_fn(|i| self.0.get().wrapping_mul(31).wrapping_add(i as u8)))
    }
    fn hash(&self, _: &[u8]) -> Option<[u8; 32]> {
        None
    }
    fn is_point(&self, _: &[u8; 65]) -> bool {
        false
    }
    fn signed(&self, _: &[u8; 65], _: &[u8; 32], _: &[u8; 64]) -> bool {
        false
    }
}

/// Always the same bytes.
struct Same(u8);

impl Crypto for Same {
    fn random(&self) -> Option<[u8; 32]> {
        Some([self.0; 32])
    }
    fn hash(&self, _: &[u8]) -> Option<[u8; 32]> {
        None
    }
    fn is_point(&self, _: &[u8; 65]) -> bool {
        false
    }
    fn signed(&self, _: &[u8; 65], _: &[u8; 32], _: &[u8; 64]) -> bool {
        false
    }
}

#[test]
fn a_group_stands_once_among_three_and_in_every_place() {
    let counts = Counts(std::cell::Cell::new(0));
    let mut places = [0; 3];
    for _ in 0..255 {
        let (three, at) = among("AB2C", &counts).unwrap();
        assert_eq!(three[at], "AB2C");
        assert!(three[0] != three[1] && three[1] != three[2] && three[0] != three[2], "{three:?}");
        assert!(three.iter().all(|g| g.len() == 4 && g.bytes().all(|b| LETTERS.contains(&b))), "{three:?}");
        places[at] += 1;
    }
    assert!(places.iter().all(|n| *n > 60), "{places:?}");
    // Rather none than the same group twice.
    assert_eq!(among("AB2C", &Same(9)), None);
}
