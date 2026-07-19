//! OS entropy helpers for identifiers and UI selection.

use std::fs::File;
use std::io::Read;

use crate::core::errors::{IiError, Result};

fn fill_random(buf: &mut [u8]) -> Result<()> {
    let mut file = File::open("/dev/urandom").map_err(|e| {
        IiError::IoError(std::io::Error::new(
            e.kind(),
            format!("failed to open /dev/urandom: {}", e),
        ))
    })?;
    file.read_exact(buf).map_err(|e| {
        IiError::IoError(std::io::Error::new(
            e.kind(),
            format!("failed to read /dev/urandom: {}", e),
        ))
    })?;
    Ok(())
}

fn apply_uuid_v4_bits(bytes: &mut [u8; 16]) {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
}

fn format_uuid_hyphenated(bytes: [u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
    )
}

fn format_uuid_simple(bytes: [u8; 16]) -> String {
    crate::infra::encoding::hex_encode(&bytes)
}

/// Generate a lowercase RFC 4122 version-4 UUID string (`8-4-4-4-12`).
pub fn random_uuid_v4() -> Result<String> {
    let mut bytes = [0_u8; 16];
    fill_random(&mut bytes)?;
    apply_uuid_v4_bits(&mut bytes);
    Ok(format_uuid_hyphenated(bytes))
}

/// Generate a 32-character lowercase hex UUID (no hyphens), matching `Uuid::simple()`.
pub fn random_uuid_v4_simple() -> Result<String> {
    let mut bytes = [0_u8; 16];
    fill_random(&mut bytes)?;
    apply_uuid_v4_bits(&mut bytes);
    Ok(format_uuid_simple(bytes))
}

/// Uniform index in `0..upper_bound` using rejection sampling.
///
/// Returns an error when `upper_bound` is zero.
pub fn random_index(upper_bound: usize) -> Result<usize> {
    if upper_bound == 0 {
        return Err(IiError::InvalidOperation(
            "random_index requires a non-zero upper bound".to_string(),
        ));
    }
    // Rejection sampling avoids modulo bias.
    let bound = upper_bound as u64;
    let max = u64::MAX - (u64::MAX % bound);
    loop {
        let mut buf = [0_u8; 8];
        fill_random(&mut buf)?;
        let value = u64::from_le_bytes(buf);
        if value < max {
            return Ok((value % bound) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_hyphenated_uuid_shape_and_version() {
        let mut bytes = [0x11_u8; 16];
        apply_uuid_v4_bits(&mut bytes);
        let s = format_uuid_hyphenated(bytes);
        assert_eq!(s.len(), 36);
        assert_eq!(&s[14..15], "4");
        let variant_nibble = u8::from_str_radix(&s[19..20], 16).unwrap();
        assert!((8..=0xb).contains(&variant_nibble));
        assert_eq!(s.chars().filter(|c| *c == '-').count(), 4);
    }

    #[test]
    fn formats_simple_uuid_as_32_hex() {
        let mut bytes = [0xab_u8; 16];
        apply_uuid_v4_bits(&mut bytes);
        let s = format_uuid_simple(bytes);
        assert_eq!(s.len(), 32);
        assert!(s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    }

    #[test]
    fn random_index_rejects_zero() {
        assert!(random_index(0).is_err());
    }
}
