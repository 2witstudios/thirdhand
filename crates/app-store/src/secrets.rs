//! The key, the tokens it signs, and the words that may never be shown.

use std::collections::BTreeSet;
use std::fmt;

use p256::SecretKey;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::DecodePrivateKey;
use serde_json::json;
use sha2::{Digest, Sha256};

/// Apple refuses a token that lives longer than 20 minutes.
const LIFE: u64 = 15 * 60;
/// Shorter words would blank out ordinary text.
const SHORTEST: usize = 4;

/// Everything that may not be shown, kept to be taken out of whatever is said.
#[derive(Clone, Default)]
pub struct Secrets(BTreeSet<String>);

impl Secrets {
    /// Remembers a secret, whole and line by line, since a key is quoted by its lines.
    pub fn add(&mut self, secret: &str) {
        if secret.len() >= SHORTEST && !secret.contains('\n') {
            self.0.insert(secret.trim().to_owned());
        }
        // A variable often keeps line ends as the two characters `\n`.
        let secret = secret.replace("\\n", "\n");
        let lines = secret.lines().map(str::trim).filter(|l| l.len() >= SHORTEST && !l.starts_with("-----"));
        self.0.extend(lines.map(str::to_owned));
    }

    /// The same text without any secret.
    pub fn hide(&self, text: &str) -> String {
        let mut longest: Vec<&String> = self.0.iter().collect();
        longest.sort_by_key(|s| std::cmp::Reverse(s.len()));
        longest.iter().fold(text.to_owned(), |t, s| t.replace(s.as_str(), "[hidden]"))
    }
}

impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secrets({})", self.0.len())
    }
}

/// What only someone with this seal can make of a text, and nobody can guess the text from.
pub(crate) fn sealed(seal: &[u8; 32], text: &str) -> String {
    let inner = Sha256::new().chain_update(seal).chain_update(text).finalize();
    let outer = Sha256::new().chain_update(seal).chain_update(inner).finalize();
    outer.iter().map(|b| format!("{b:02x}")).collect()
}

/// An App Store Connect API key.
pub struct Key {
    signer: SigningKey,
    id: String,
    /// A team key has one. An individual key doesn't.
    issuer: Option<String>,
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key")
    }
}

impl Key {
    /// Reads the contents of Apple's `.p8` file. The reason for a failure never quotes them.
    pub fn read(contents: &str, id: &str, issuer: Option<&str>) -> Result<Key, String> {
        // A variable often keeps line ends as the two characters `\n`.
        let pem = contents.replace("\\n", "\n");
        let secret = SecretKey::from_pkcs8_pem(pem.trim())
            .map_err(|_| "it isn't the contents of an App Store Connect key file (.p8)".to_owned())?;
        Ok(Key { signer: secret.into(), id: id.to_owned(), issuer: issuer.map(str::to_owned) })
    }

    /// A secret of its own that only this key gives, and always the same: for telling what was made with it.
    pub(crate) fn seal(&self) -> [u8; 32] {
        let signature: Signature = self.signer.sign(b"app-store: what this tool wrote itself");
        Sha256::digest(signature.to_bytes()).into()
    }

    /// A signed token, good from `now` (in seconds since 1970) for a quarter of an hour.
    pub fn token(&self, now: u64) -> String {
        let head = json!({ "alg": "ES256", "kid": self.id, "typ": "JWT" });
        // A little earlier, for a clock that runs ahead of Apple's.
        let mut claims = json!({ "iat": now - 30, "exp": now + LIFE, "aud": "appstoreconnect-v1" });
        match &self.issuer {
            Some(issuer) => claims["iss"] = json!(issuer),
            None => claims["sub"] = json!("user"),
        }
        let text =
            format!("{}.{}", base64(head.to_string().as_bytes()), base64(claims.to_string().as_bytes()));
        let signature: Signature = self.signer.sign(text.as_bytes());
        format!("{text}.{}", base64(&signature.to_bytes()))
    }
}

/// Base 64 for web addresses, without padding, as tokens want it.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let whole = three.iter().fold(0_u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..=three.len() {
            out.push(char::from(LETTERS[(whole >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_as_in_the_standard() {
        for (plain, coded) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("foob", "Zm9vYg")] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
        assert_eq!(base64(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn a_secret_is_hidden_whole_and_by_its_lines() {
        let mut secrets = Secrets::default();
        secrets.add("-----BEGIN PRIVATE KEY-----\nabcdefgh\nijklmnop\n-----END PRIVATE KEY-----");
        secrets.add("-----BEGIN-----\\nqrstuvwx\\n-----END-----");
        assert_eq!(secrets.hide("qrstuvwx"), "[hidden]");
        secrets.add("abc");
        assert_eq!(secrets.hide("x abcdefgh y ijklmnop abc"), "x [hidden] y [hidden] abc");
        assert_eq!(format!("{secrets:?}"), "Secrets(4)");
    }

    #[test]
    fn a_wrong_key_is_not_quoted() {
        let error = Key::read("hunter2hunter2", "K", None).unwrap_err();
        assert!(!error.contains("hunter2"), "{error}");
    }

    #[test]
    fn a_seal_is_the_keys_own_and_stays_the_same() {
        let key = |seed: u8, id: &str| {
            let signer = SigningKey::from_slice(&[seed; 32]).unwrap();
            Key { signer, id: id.to_owned(), issuer: None }.seal()
        };
        assert_eq!(key(1, "a"), key(1, "b"));
        assert_ne!(key(1, "a"), key(2, "a"));
    }
}
