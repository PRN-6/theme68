use sha2::{Digest, Sha256};
use theme68_common::{Result, Theme68Error};

/// Computes the lowercase hexadecimal SHA-256 digest for `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Verifies `bytes` against an expected 64-character hex SHA-256 digest.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<()> {
    if expected_hex.len() != 64 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Theme68Error::Security(
            "expected SHA-256 hash must be 64 hexadecimal characters".to_string(),
        ));
    }
    let actual = sha256_hex(bytes);
    // Constant-length XOR check across normalized lowercase ASCII bytes.
    let expected_lower = expected_hex.to_ascii_lowercase();
    let mut diff = 0u8;
    for (a, b) in actual.bytes().zip(expected_lower.bytes()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(Theme68Error::Security(format!(
            "asset SHA-256 integrity check failed (expected {expected_lower}, got {actual})"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_matching_hash_and_rejects_mismatch() {
        let data = b"theme68-asset-bytes";
        let digest = sha256_hex(data);
        assert!(verify_sha256(data, &digest).is_ok());
        assert!(verify_sha256(b"tampered", &digest).is_err());
        assert!(verify_sha256(data, "not-a-hash").is_err());
    }
}
