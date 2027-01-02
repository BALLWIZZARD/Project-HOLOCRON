use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub const KDF_ITERATIONS: u32 = 120_000;

pub fn hash_password(password: &[u8], salt: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(salt).expect("HMAC accepts any length key");
    mac.update(password);
    let first = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&first);
    for _ in 1..KDF_ITERATIONS {
        let mut mac2 = HmacSha256::new_from_slice(salt).expect("HMAC accepts any length key");
        mac2.update(&out);
        mac2.update(password);
        out.copy_from_slice(&mac2.finalize().into_bytes());
    }
    out
}

pub fn verify_password(password: &[u8], salt: &[u8], expected: &[u8]) -> bool {
    hash_password(password, salt) == *expected
}
