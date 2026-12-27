//! Verification of ii release manifests. The public key is provisioned in source.
use ring::signature::{UnparsedPublicKey, ED25519};

pub const PUBLIC_KEY_HEX: &str = "6b1d5555159217577d4d3a2a0ce2b74055d25c495e529dbe448805c797d6bd1d";
const PUBLIC_KEY: [u8; 32] = [
    0x6b, 0x1d, 0x55, 0x55, 0x15, 0x92, 0x17, 0x57, 0x7d, 0x4d, 0x3a, 0x2a, 0x0c, 0xe2, 0xb7, 0x40,
    0x55, 0xd2, 0x5c, 0x49, 0x5e, 0x52, 0x9d, 0xbe, 0x44, 0x88, 0x05, 0xc7, 0x97, 0xd6, 0xbd, 0x1d,
];

pub fn verify_manifest(tag: &str, manifest: &[u8], signature: &[u8]) -> Result<(), String> {
    verify_with_key(tag, manifest, signature, &PUBLIC_KEY)
}

pub fn verify_with_key(
    tag: &str,
    manifest: &[u8],
    signature: &[u8],
    key: &[u8],
) -> Result<(), String> {
    if !tag.starts_with('v')
        || tag.len() > 128
        || !tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+_".contains(&b))
        || manifest.len() > 4 * 1024 * 1024
        || signature.len() != 64
    {
        return Err("Invalid release verification input".into());
    }
    let mut message = b"ii-release-v1\0".to_vec();
    message.extend_from_slice(tag.as_bytes());
    message.push(0);
    message.extend_from_slice(manifest);
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&message, signature)
        .map_err(|_| "Release signature verification failed".into())
}

pub fn checksum(manifest: &str, asset: &str) -> Result<String, String> {
    let mut found = None;
    for line in manifest.lines() {
        let mut fields = line.split_whitespace();
        let hash = fields.next().ok_or("Malformed checksum entry")?;
        let name = fields.next().ok_or("Malformed checksum entry")?;
        let name = name.strip_prefix('*').unwrap_or(name);
        let name = name.strip_prefix("./").unwrap_or(name);
        if fields.next().is_some()
            || hash.len() != 64
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || name.contains('/')
            || name == "."
            || name == ".."
        {
            return Err("Malformed checksum entry".into());
        }
        if name == asset && found.replace(hash.to_ascii_lowercase()).is_some() {
            return Err("Duplicate asset checksum".into());
        }
    }
    found.ok_or_else(|| "Missing asset checksum".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const MANIFEST: &[u8] = include_bytes!("../tests/fixtures/release-signature/SHA256SUMS");
    fn signature() -> Vec<u8> {
        let hex = include_str!("../tests/fixtures/release-signature/SHA256SUMS.ed25519").trim();
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn verifies_only_the_signed_tag_and_bytes() {
        assert!(verify_manifest("v1.2.3", MANIFEST, &signature()).is_ok());
        assert!(verify_manifest("v1.2.4", MANIFEST, &signature()).is_err());
        assert!(verify_manifest("v1.2.3", b"altered", &signature()).is_err());
        assert!(verify_manifest("v1.2.3", MANIFEST, &[]).is_err());
    }

    #[test]
    fn rejects_duplicate_and_missing_checksums() {
        let manifest = std::str::from_utf8(MANIFEST).unwrap();
        let name = "ii-v1.2.3-x86_64-linux.tar.gz";
        assert!(checksum(manifest, name).is_ok());
        assert!(checksum(&format!("{manifest}{manifest}"), name).is_err());
        assert!(checksum(manifest, "other").is_err());
    }
}
