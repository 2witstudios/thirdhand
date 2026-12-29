//! The example of `docs/questions.md`, part 7, with Windows' own cryptography, and all that mustn't count as that yes.
#![cfg(windows)]
#![allow(clippy::expect_used)]

use asking::{Crypto, Key, Signed, Told, Word};
use serde_json::{Value, json};
use windows_hands::signed;

const KEY: &str = "BK_zAKXBczeZBhH_-8CKAaA4i0qdLwgbcT62t99VKSeKiQ5CRrYr6K3zBJVMKX5zYW0dpnaj_I2SYlsSV5my0B0";
const SIGNATURE: &str =
    "rnpvsoENlyoRAiKI7GV--vpAEzd-pT3NEJ2rLSZUhqZgJ193sw-Kmnd98O3Be6Eqafse5FgfryTmcXP6E6va4Q";
/// SHA-256 of Q, as the example has it.
const HASH: &str = "db0df265d6d176628499849f224e791eb50ed29e7917848ec86051437542bec3";

/// Windows', but the numbers it draws are the ones of the example, or of another question.
struct Fixed(u8);

impl Crypto for Fixed {
    fn random(&self) -> Option<[u8; 32]> {
        Some(std::array::from_fn(|i| i as u8 + self.0))
    }
    fn hash(&self, of: &[u8]) -> Option<[u8; 32]> {
        signed::hash(of)
    }
    fn is_point(&self, key: &[u8; 65]) -> bool {
        signed::is_point(key)
    }
    fn signed(&self, key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
        signed::signed(key, hash, signature)
    }
}

fn question(job: bool, computer: &str, drawn: u8) -> Signed {
    let words = [
        "Click “Tidy up”.",
        "Window: Notes",
        "The program that asks says it is for: Release notes",
        "“Allow for up to 12 hours” is for this button, also with other things filled in, and for everything that asks through the same connection. It ends sooner when that closes.",
        "1 phone can answer on this PC.",
    ]
    .map(str::to_owned);
    let heading = "An agent wants to do this in Notes:";
    let told = Told { computer, heading, words: &words, job, ends: 1_798_502_400 };
    Signed::new(&told, &Fixed(drawn)).expect("it fits")
}

fn key(text: &str) -> Key {
    Key::read(text, &Fixed(0)).expect("a key")
}

fn answer() -> Value {
    json!({"action": "accept", "content": {"allow": "once"},
        "_meta": {"dev.thirdhand/signed": {"key": key(KEY).id(), "signature": SIGNATURE}}})
}

/// How far it lets go, and by whom.
fn yes(question: &Signed, answer: &Value, keys: &[Key]) -> Option<Word> {
    let (word, by) = question.yes(answer, keys, &Fixed(0))?;
    assert_eq!(by.id(), answer["_meta"]["dev.thirdhand/signed"]["key"]);
    Some(word)
}

#[test]
fn the_example_counts() {
    let (question, key) = (question(true, "Office PC", 0), key(KEY));
    assert_eq!(question.id(), "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8");
    assert_eq!(key.id(), "kau9L4tyjceMnbE_P56Mu6VyD1sHl-f5yoYT5T0_PPI");
    assert_eq!(key.code().join("-"), "732V-OZYB-VG52-HCVZ");
    assert_eq!(yes(&question, &answer(), &[key]), Some(Word::Once));
    // The hash over all of Q is the one the signature was made for.
    let hash = signed::hash(&bytes(question.text())).expect("a hash");
    assert_eq!(hash.map(|b| format!("{b:02x}")).concat(), HASH);
}

/// What names the public key of the iPhone app's answer: the SHA-256 of it. Nothing secret.
const SIGNER: &str = "oSfH9MH0WJNcZtu13YN24WgcHu-rJcTyeOMmqOh3mXE";

/// An answer to the same question by PurePoint's iPhone app, made by its own code: `signed-answer/answer.json` among the
/// fixtures there.
#[test]
fn an_answer_of_purepoints_app_counts() {
    let theirs =
        key("BHt_OcDO85kEwUEkSUHi_VZTo-4FyldndGEbyakcsykSV2Mos-abPAJ4HS29M7zKCM3GVx5VkPhA5gjJesFqofs");
    assert_eq!(theirs.code().join("-"), "X62E-JJXV-5O3P-R66M");
    let mut said = answer();
    said["_meta"]["dev.thirdhand/signed"] = json!({"key": SIGNER,
        "signature": "g5yrx07PDOmNuko4z672HRwZOumWjQt2-zKp0PiX2Y3nbi_GxSvcO2SMcOCiNvyIifFjDUI0nKkgkBrDgO_xRQ"});
    let question = question(true, "Office PC", 0);
    assert_eq!(
        question.text(),
        "eyJ2IjoxLCJpZCI6IkFBRUNBd1FGQmdjSUNRb0xEQTBPRHhBUkVoTVVGUllYR0JrYUd4d2RIaDgiLCJjb21wdXRlciI6Ik9mZmljZSBQQyIsImhlYWRpbmciOiJBbiBhZ2VudCB3YW50cyB0byBkbyB0aGlzIGluIE5vdGVzOiIsIndvcmRzIjpbIkNsaWNrIOKAnFRpZHkgdXDigJ0uIiwiV2luZG93OiBOb3RlcyIsIlRoZSBwcm9ncmFtIHRoYXQgYXNrcyBzYXlzIGl0IGlzIGZvcjogUmVsZWFzZSBub3RlcyIsIuKAnEFsbG93IGZvciB1cCB0byAxMiBob3Vyc-KAnSBpcyBmb3IgdGhpcyBidXR0b24sIGFsc28gd2l0aCBvdGhlciB0aGluZ3MgZmlsbGVkIGluLCBhbmQgZm9yIGV2ZXJ5dGhpbmcgdGhhdCBhc2tzIHRocm91Z2ggdGhlIHNhbWUgY29ubmVjdGlvbi4gSXQgZW5kcyBzb29uZXIgd2hlbiB0aGF0IGNsb3Nlcy4iLCIxIHBob25lIGNhbiBhbnN3ZXIgb24gdGhpcyBQQy4iXSwib2ZmZXJzIjpbIm9uY2UiLCJqb2IiXSwic2Vjb25kcyI6NjAwLCJlbmRzIjoxNzk4NTAyNDAwfQ"
    );
    assert_eq!(yes(&question, &said, &[theirs]), Some(Word::Once));
    assert_eq!(yes(&question, &said, &[key(KEY)]), None);
}

const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Another way to write base64url than the one that is tested, and to read it.
fn letters(bytes: &[u8]) -> String {
    let mut bits: String = bytes.iter().map(|b| format!("{b:08b}")).collect();
    bits.push_str(&"0".repeat((6 - bits.len() % 6) % 6));
    let letter = |i| &LETTERS[usize::from_str_radix(&bits[i..i + 6], 2).expect("bits")..][..1];
    (0..bits.len()).step_by(6).map(letter).collect()
}

fn bytes(text: &str) -> Vec<u8> {
    let bits: String = text.chars().map(|c| format!("{:06b}", LETTERS.find(c).expect("a letter"))).collect();
    let whole = bits.len() / 8 * 8;
    (0..whole).step_by(8).map(|i| u8::from_str_radix(&bits[i..i + 8], 2).expect("bits")).collect()
}

#[test]
fn nothing_else_does() {
    let (asked, keys) = (question(true, "Office PC", 0), [key(KEY)]);
    let changed = |path: &str, to: Value| {
        let mut answer = answer();
        *answer.pointer_mut(path).expect("it is there") = to;
        answer
    };
    let (at_key, at_signature) =
        ("/_meta/dev.thirdhand~1signed/key", "/_meta/dev.thirdhand~1signed/signature");
    let mut wrong = vec![
        ("signed for `once`", changed("/content/allow", json!("job"))),
        ("a word that is never offered", changed("/content/allow", json!("always"))),
        ("a no", changed("/action", json!("decline"))),
        ("another key", changed(at_key, json!("0gi_JXK3mPzDkX1NLYl4NZVAFOPsgy_1t9y-1HR9caQ"))),
        ("one field too many", changed("/content", json!({"allow": "once", "for": "good"}))),
        ("one too many in what is signed", {
            let mut more = answer();
            more["_meta"]["dev.thirdhand/signed"]["by"] = json!("person");
            more
        }),
        ("no signature, and the person's name on it", {
            let mut name = answer();
            name["_meta"] = json!({"dev.purepoint/answered-by": "person"});
            name
        }),
        ("the signature with `=`", changed(at_signature, json!(format!("{SIGNATURE}==")))),
        (
            "a last letter that stands for the same bytes",
            changed(at_signature, json!(SIGNATURE.replace("a4Q", "a4R"))),
        ),
        ("r and s exchanged", changed(at_signature, json!(exchanged()))),
    ];
    // One letter of the signature is another.
    wrong.extend((0..SIGNATURE.len()).map(|i| {
        let mut other = SIGNATURE.to_owned();
        other.replace_range(i..=i, if &SIGNATURE[i..=i] == "A" { "B" } else { "A" });
        ("another signature", changed(at_signature, json!(other)))
    }));
    for (what, answer) in wrong {
        assert_eq!(asked.yes(&answer, &keys, &Fixed(0)), None, "{what}: {answer}");
    }
    assert_eq!(asked.yes(&answer(), &[], &Fixed(0)), None, "a phone that isn't connected");
    // Both are connected, so only the signature tells them apart.
    let (second, _) = job_for(&asked);
    let theirs = changed(at_key, json!(second.id()));
    assert_eq!(asked.yes(&theirs, &[key(KEY), second], &Fixed(0)), None, "signed by the other phone");
    for (what, other) in [
        ("the question of another PC", question(true, "Office PD", 0)),
        ("another question with the same words", question(true, "Office PC", 1)),
        ("one that offers less", question(false, "Office PC", 0)),
    ] {
        assert_eq!(other.yes(&answer(), &keys, &Fixed(0)), None, "{what}");
    }
}

fn exchanged() -> String {
    let all = bytes(SIGNATURE);
    letters(&[&all[32..], &all[..32]].concat())
}

/// A yes for all of this job, rightly signed for just this question with a key that is made here.
fn job_for(asked: &Signed) -> (Key, Value) {
    use windows::Win32::Security::Cryptography::*;
    let mut held = BCRYPT_KEY_HANDLE::default();
    let (mut blob, mut signature, mut n) = ([0; 72], [0; 64], 0);
    let said = [b"dev.thirdhand/answer/1\0", &signed::hash(&bytes(asked.text())).expect("a hash")[..], &[2]];
    let hash = signed::hash(&said.concat()).expect("a hash");
    // SAFETY: a key of our own, and buffers of the size that P-256 has.
    unsafe {
        assert!(BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut held, 256, 0).is_ok());
        assert!(BCryptFinalizeKeyPair(held, 0).is_ok());
        assert!(BCryptExportKey(held, None, BCRYPT_ECCPUBLIC_BLOB, Some(&mut blob), &mut n, 0).is_ok());
        assert!(BCryptSignHash(held, None, &hash, Some(&mut signature), &mut n, BCRYPT_FLAGS(0)).is_ok());
    }
    let key = key(&letters(&[&[4], &blob[8..]].concat()));
    let signed = json!({"key": key.id(), "signature": letters(&signature)});
    let answer =
        json!({"action": "accept", "content": {"allow": "job"}, "_meta": {"dev.thirdhand/signed": signed}});
    (key, answer)
}

#[test]
fn job_counts_only_where_it_is_offered() {
    let (offered, not) = (question(true, "Office PC", 0), question(false, "Office PC", 0));
    let (mine, answer) = job_for(&offered);
    assert_eq!(yes(&offered, &answer, &[key(KEY), mine]), Some(Word::Job));
    let (mine, answer) = job_for(&not);
    assert_eq!(not.yes(&answer, &[mine], &Fixed(0)), None);
}

#[test]
fn what_is_no_key() {
    let cut = &KEY[..KEY.len() - 4];
    for wrong in
        ["", "=", cut, &format!("{KEY}AAAA"), &KEY.replacen("BK", "AK", 1), &KEY.replacen('_', "/", 1)]
    {
        assert_eq!(Key::read(wrong, &Fixed(0)), None, "{wrong}");
    }
    // 65 bytes that begin as they should, and are no point of the curve.
    assert!(Key::read(KEY, &Fixed(0)).is_some());
    let other = if &KEY[50..51] == "A" { "B" } else { "A" };
    let off = [&KEY[..50], other, &KEY[51..]].concat();
    assert_eq!(Key::read(&off, &Fixed(0)), None);
}

#[test]
fn one_that_is_too_long_isnt_sent() {
    let told = |heading: &str, computer: &str| {
        let told = Told { computer, heading, words: &[], job: false, ends: 0 };
        Signed::new(&told, &Fixed(0)).is_some()
    };
    let around = bytes(
        Signed::new(&Told { computer: "", heading: "", words: &[], job: false, ends: 0 }, &Fixed(0))
            .expect("it fits")
            .text(),
    )
    .len();
    assert!(told(&"a".repeat(16_384 - around), "") && !told(&"a".repeat(16_385 - around), ""));
    assert!(told("", &"é".repeat(60)) && !told("", &"é".repeat(61)));
}
