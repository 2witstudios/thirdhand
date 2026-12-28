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

/// Whether this key signed this hash: ECDSA over P-256, r and s one after the other. The key is its point, uncompressed.
/// One that is no point of the curve signed nothing.
pub fn signed(key: &[u8; 65], hash: &[u8; 32], signature: &[u8; 64]) -> bool {
    let blob = [&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes(), &32_u32.to_le_bytes(), &key[1..]].concat();
    let mut held = BCRYPT_KEY_HANDLE::default();
    // SAFETY: the blob is laid out as `BCRYPT_ECCKEY_BLOB` asks, and the key is let go right after its one use.
    unsafe {
        let is_one = BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            &mut held,
            &blob,
            0,
        );
        if key[0] != 4 || is_one.is_err() {
            return false;
        }
        let right = BCryptVerifySignature(held, None, hash, signature, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(held);
        right
    }
}
