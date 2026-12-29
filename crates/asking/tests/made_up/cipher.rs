//! A cipher that proves nothing, and what a phone and a client answer with it. Base64url is written in another way here than
//! the one that is tested.

use std::sync::Mutex;

use asking::{Crypto, Key};
use serde_json::{Value, json};

pub(crate) struct Fake;

impl Crypto for Fake {
    fn random(&self) -> Option<[u8; 32]> {
        static COUNT: Mutex<u8> = Mutex::new(0);
        let mut count = COUNT.lock().unwrap();
        *count = count.wrapping_add(1);
        Some(std::array::from_fn(|i| count.wrapping_mul(37).wrapping_add(i as u8)))
    }
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        let mut all = [7_u8; 32];
        for (i, byte) in of.iter().enumerate() {
            all[i % 32] = all[i % 32].wrapping_mul(33).wrapping_add(*byte).wrapping_add(i as u8);
        }
        Some(all)
    }
    fn is_point(&self, key: &[u8; 65]) -> bool {
        key[1..] != [0; 64]
    }
    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
        signature[..32] == *hash && signature[32..] == key[1..33]
    }
}

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub(crate) fn encoded(bytes: &[u8]) -> String {
    let mut bits: String = bytes.iter().map(|b| format!("{b:08b}")).collect();
    bits.push_str(&"0".repeat((6 - bits.len() % 6) % 6));
    let letter = |i| char::from(LETTERS[usize::from_str_radix(&bits[i..i + 6], 2).unwrap()]);
    (0..bits.len()).step_by(6).map(letter).collect()
}

pub(crate) fn decoded(text: &str) -> Vec<u8> {
    let place = |c| LETTERS.iter().position(|l| *l == c).unwrap();
    let bits: String = text.bytes().map(|c| format!("{:06b}", place(c))).collect();
    let bytes = (0..bits.len() / 8).map(|i| u8::from_str_radix(&bits[i * 8..i * 8 + 8], 2).unwrap());
    bytes.collect()
}

pub(crate) fn point(of: u8) -> [u8; 65] {
    let mut point = [of; 65];
    point[0] = 4;
    point
}

pub(crate) fn key(of: u8) -> Key {
    Key::read(&encoded(&point(of)), &Fake).unwrap()
}

/// What the phone with this key signs for the question that travelled like this.
pub(crate) fn signs(text: &str, of: u8) -> Value {
    let hash = Fake.hash(&decoded(text)).unwrap();
    let said = Fake.hash(&[b"dev.thirdhand/answer/1\0", &hash[..], &[1]].concat()).unwrap();
    let signature = encoded(&[&said[..], &point(of)[1..33]].concat());
    let signed = json!({"key": key(of).id(), "signature": signature});
    json!({"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.thirdhand/signed": signed}})
}

pub(crate) fn heard(id: &str) -> Value {
    json!({"action": "cancel", "_meta": {"dev.thirdhand/ended": id}})
}
