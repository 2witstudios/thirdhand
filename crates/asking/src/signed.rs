//! A question that the person's phone answers with a signature, where nobody can be vouched for: the bytes that travel,
//! and what counts as a yes. `docs/questions.md`, part 7.

use serde_json::{Map, Value, json};

use crate::answer::Word;
use crate::question::KEY;

/// The most a question takes, in bytes.
const LONGEST: usize = 16_384;
/// How long one is open, at the phones and in the window, in seconds. This is the one place that says it.
pub const OPEN: u64 = 600;
/// The longest name of a computer, in characters.
const COMPUTER: usize = 60;
const SIGNED: &str = "dev.thirdhand/signed";

/// What the system does for it. The rest is the same everywhere.
pub trait Crypto {
    /// 32 bytes that nobody can foretell.
    fn random(&self) -> Option<[u8; 32]>;
    /// SHA-256.
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]>;
    /// Whether this is a point of the curve P-256, uncompressed.
    fn is_point(&self, key: &[u8; 65]) -> bool;
    /// Whether this key signed this hash: ECDSA over P-256, r and s one after the other.
    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool;
}

/// A phone's public key.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Key {
    point: [u8; 65],
    id: String,
    code: [String; 4],
}

impl Key {
    /// From its 65 bytes in base64url. Nothing if they are no point of the curve.
    pub fn read(text: &str, crypto: &dyn Crypto) -> Option<Key> {
        let point: [u8; 65] = decoded(text)?.try_into().ok()?;
        let whole = |of: &[u8]| crypto.hash(of);
        let code = whole(&[b"dev.thirdhand/connect/1\0", &point[..]].concat())?;
        // Five bits a letter, so 10 bytes are 16 letters.
        let bits = code[..10].iter().fold(0_u128, |all, byte| all << 8 | u128::from(*byte));
        let letter =
            |n: usize| char::from(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[(bits >> (75 - 5 * n) & 31) as usize]);
        let code = [0, 4, 8, 12].map(|group| (group..group + 4).map(letter).collect());
        (point[0] == 4 && crypto.is_point(&point)).then_some(Key {
            point,
            id: encoded(&whole(&point)?),
            code,
        })
    }

    /// What it is called in messages.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The four groups that the person compares with their phone.
    pub fn code(&self) -> &[String; 4] {
        &self.code
    }
}

/// What a question says.
#[derive(Clone, Copy, Debug)]
pub struct Told<'a> {
    /// The computer's name.
    pub computer: &'a str,
    /// What thirdhand's own window says as well: the heading, and below it line by line.
    pub heading: &'a str,
    #[allow(missing_docs)]
    pub words: &'a [String],
    /// Whether a yes for all of this job is offered.
    pub job: bool,
    /// When its time is over, in seconds since 1970. Only for showing.
    pub ends: u64,
}

/// One question on its way to the phones. Only this one's answer counts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Signed {
    id: String,
    text: String,
    hash: [u8; 32],
    job: bool,
}

impl Signed {
    /// Writes it, once. Nothing if it can't be told whole.
    pub fn new(told: &Told<'_>, crypto: &dyn Crypto) -> Option<Signed> {
        let Told { computer, heading, words, job, ends } = *told;
        let id = encoded(&crypto.random()?);
        let offers = if job { json!(["once", "job"]) } else { json!(["once"]) };
        let written = format!(
            r#"{{"v":1,"id":"{id}","computer":{},"heading":{},"words":{},"offers":{offers},"seconds":{OPEN},"ends":{ends}}}"#,
            json!(computer),
            json!(heading),
            json!(words),
        );
        let fits = written.len() <= LONGEST && computer.chars().count() <= COMPUTER;
        let hash = crypto.hash(written.as_bytes())?;
        fits.then(|| Signed { id, text: encoded(written.as_bytes()), hash, job })
    }

    /// What it is called in messages.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The words that can be signed for.
    pub(crate) fn offers(&self) -> &'static [&'static str] {
        if self.job { &["once", "job"] } else { &["once"] }
    }

    /// As it travels.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The yes in an answer, and the phone that gave it: one of `keys`, which are connected now. Whoever carried it can
    /// say what they like beside it.
    pub fn yes<'k>(&self, answer: &Value, keys: &'k [Key], crypto: &dyn Crypto) -> Option<(Word, &'k Key)> {
        let [allow] = only(&answer["content"], [KEY])?;
        let word = [Word::Once, Word::Job].into_iter().find(|w| w.text() == allow)?;
        let number = match word {
            Word::Job if self.job => 2,
            Word::Once => 1,
            _ => return None,
        };
        let [key, signature] = only(&answer["_meta"][SIGNED], ["key", "signature"])?;
        let key = keys.iter().find(|k| k.id == key)?;
        let signature = decoded(signature)?.try_into().ok()?;
        let said = [b"dev.thirdhand/answer/1\0", &self.hash[..], &[number]].concat();
        let right =
            answer["action"] == "accept" && crypto.signed(&key.point, &crypto.hash(&said)?, &signature);
        right.then_some((word, key))
    }
}

/// These fields of an object that has no others, each a text.
fn only<'v, const N: usize>(object: &'v Value, names: [&str; N]) -> Option<[&'v str; N]> {
    let fields: &Map<String, Value> = object.as_object().filter(|o| o.len() == N)?;
    let texts: Vec<&str> = names.iter().map_while(|n| fields.get(*n)?.as_str()).collect();
    texts.try_into().ok()
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// In base64url, without `=`.
fn encoded(bytes: &[u8]) -> String {
    let four = |three: &[u8]| {
        let bits = (0..3).fold(0, |all, i| all << 8 | usize::from(three.get(i).copied().unwrap_or(0)));
        (0..=three.len()).map(move |i| char::from(LETTERS[bits >> (18 - 6 * i) & 63]))
    };
    bytes.chunks(3).flat_map(four).collect()
}

/// The bytes. Nothing if it isn't the one way to write them.
fn decoded(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    for four in text.as_bytes().chunks(4) {
        let place = |letter: &u8| LETTERS.iter().position(|l| l == letter);
        let bits =
            four.iter().try_fold(0, |all, letter| Some(all << 6 | place(letter)?))? << (6 * (4 - four.len()));
        bytes.extend((1..four.len()).map(|i| (bits >> (24 - 8 * i) & 255) as u8));
    }
    (encoded(&bytes) == text).then_some(bytes)
}
