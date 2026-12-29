//! Windows' own cryptography, for the answers that a phone signs.

use windows::Win32::Security::Cryptography::*;

/// 32 bytes of the system's random numbers.
pub fn random() -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    // SAFETY: an ordinary call with a buffer of ours.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(bytes)
}

/// SHA-256.
pub fn hash(of: &[u8]) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    // SAFETY: as above. The handle is one that always is there.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, of, &mut hash) }.is_ok().then_some(hash)
}

/// Whether this is a point of the curve P-256, uncompressed. Windows takes no other as a key.
pub fn is_point(key: &[u8; 65]) -> bool {
    with(key, |_| ()).is_some()
}

/// Whether this key signed this hash: ECDSA over P-256, r and s one after the other. The key is its point, uncompressed.
/// One that is no point of the curve signed nothing.
pub fn signed(key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
    // SAFETY: an ordinary call with buffers of ours.
    let right = |held| unsafe { BCryptVerifySignature(held, None, hash, signature, BCRYPT_FLAGS(0)) }.is_ok();
    with(key, right).unwrap_or(false)
}

/// Does this with the key, if it is one.
fn with<T>(key: &[u8; 65], does: impl FnOnce(BCRYPT_KEY_HANDLE) -> T) -> Option<T> {
    let blob = [&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes(), &32_u32.to_le_bytes(), &key[1..]].concat();
    let mut held = BCRYPT_KEY_HANDLE::default();
    // SAFETY: the blob is laid out as `BCRYPT_ECCKEY_BLOB` asks, and the key is let go right after its one use.
    unsafe {
        let (alg, kind) = (BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECCPUBLIC_BLOB);
        let is_one = key[0] == 4 && BCryptImportKeyPair(alg, None, kind, &mut held, &blob, 0).is_ok();
        if !is_one {
            return None;
        }
        let done = does(held);
        let _ = BCryptDestroyKey(held);
        Some(done)
    }
}
