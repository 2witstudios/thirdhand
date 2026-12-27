//! The practice key, and whether a request carries a token signed with it.

use std::cell::RefCell;
use std::sync::LazyLock;

use app_store::wire::Request;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::pkcs8::EncodePrivateKey;
use serde_json::Value;

thread_local! {
    /// The last token that was good: checking a signature takes longer than all the rest.
    static GOOD: RefCell<String> = RefCell::default();
}

/// The seed of the practice key. It opens nothing.
const SEED: [u8; 32] = [7; 32];

/// The practice key as Apple's file would hold it.
pub fn key() -> String {
    static KEY: LazyLock<String> = LazyLock::new(|| {
        let secret = p256::SecretKey::from_slice(&SEED).unwrap();
        secret.to_pkcs8_pem(p256::pkcs8::LineEnding::LF).unwrap().to_string()
    });
    KEY.clone()
}

/// Checks the token as Apple does.
pub(super) fn is_good(request: &Request) -> bool {
    let bearer = request.headers.iter().find(|(n, _)| n == "Authorization");
    let Some(token) = bearer.and_then(|(_, v)| v.strip_prefix("Bearer ")) else { return false };
    if GOOD.with_borrow(|good| good == token) {
        return true;
    }
    let Some((text, signature)) = token.rsplit_once('.') else { return false };
    let signature = Signature::from_slice(&unbase64(signature)).unwrap();
    static KNOWN: LazyLock<VerifyingKey> =
        LazyLock::new(|| VerifyingKey::from(&SigningKey::from_slice(&SEED).unwrap()));
    let claims: Value = serde_json::from_slice(&unbase64(text.split_once('.').unwrap().1)).unwrap();
    let life = claims["exp"].as_u64().unwrap() - claims["iat"].as_u64().unwrap();
    let good = KNOWN.verify(text.as_bytes(), &signature).is_ok()
        && life <= 20 * 60
        && claims["aud"] == "appstoreconnect-v1"
        && claims["iss"] == "issuer-1";
    if good {
        GOOD.set(token.to_owned());
    }
    good
}

fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'-' => 62,
        _ => 63,
    };
    let bits: String = text.bytes().map(|c| format!("{:06b}", value(c))).collect();
    bits.as_bytes().chunks_exact(8).map(|b| b.iter().fold(0, |n, d| n << 1 | (d - b'0'))).collect()
}
