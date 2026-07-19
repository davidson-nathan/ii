//! Lowercase hexadecimal encoding helpers.

/// Encode `bytes` as lowercase hexadecimal (two ASCII characters per input byte).
pub fn hex_encode(input: impl AsRef<[u8]>) -> String {
    let bytes = input.as_ref();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::hex_encode;

    #[test]
    fn encodes_empty() {
        assert_eq!(hex_encode(&[]), "");
    }

    #[test]
    fn encodes_zero_and_mixed() {
        assert_eq!(hex_encode(&[0x00]), "00");
        assert_eq!(hex_encode(&[0x0f, 0xf0, 0xab]), "0ff0ab");
    }
}
