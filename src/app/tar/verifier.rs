use std::path::Path;

use crate::app::tar::{TarInstallError, TarInstallResult};
use crate::infra::download::Downloader;

#[derive(Debug, Clone, Default)]
pub struct TarVerifier;

impl TarVerifier {
    pub fn new() -> Self {
        Self
    }

    pub fn compute_sha256(&self, path: &Path) -> TarInstallResult<String> {
        let downloader = Downloader::new();
        Ok(downloader.compute_sha256(path)?)
    }

    pub fn verify(&self, path: &Path, expected_checksum: &str) -> TarInstallResult<()> {
        let computed = self.compute_sha256(path)?;
        let expected = normalize_checksum(expected_checksum);
        if computed.to_ascii_lowercase() != expected {
            return Err(TarInstallError::Checksum(format!(
                "checksum mismatch for {} (expected {}, got {})",
                path.display(),
                expected,
                computed
            )));
        }
        Ok(())
    }

    pub fn parse_sha256_file(content: &str) -> Option<String> {
        content
            .split_whitespace()
            .find(|token| is_sha256(token))
            .map(|token| token.to_ascii_lowercase())
    }

    pub fn parse_shasums256(content: &str, filename: &str) -> Option<String> {
        let mut found = None;
        for line in content.lines() {
            let mut parts = line.split_whitespace();
            let Some(checksum) = parts.next() else {
                continue;
            };
            let Some(file) = parts.next() else { continue };
            let file = file.strip_prefix('*').unwrap_or(file);
            let file = file.strip_prefix("./").unwrap_or(file);
            if file == filename {
                if found.is_some() || !is_sha256(checksum) || parts.next().is_some() {
                    return None;
                }
                found = Some(checksum.to_ascii_lowercase());
            }
        }
        found
    }

    pub fn parse_checksum_text(content: &str, filename: &str) -> Option<String> {
        Self::parse_sha256_file(content).or_else(|| Self::parse_shasums256(content, filename))
    }
}

fn normalize_checksum(value: &str) -> String {
    value
        .trim()
        .trim_start_matches("sha256:")
        .to_ascii_lowercase()
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|ch| ch.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::TarVerifier;

    #[test]
    fn parses_plain_sha256_file() {
        let content = "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9";
        let parsed = TarVerifier::parse_sha256_file(content).unwrap();
        assert_eq!(
            parsed,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
    }

    #[test]
    fn parses_shasums_file() {
        let content =
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  tool.tar.gz";
        let parsed = TarVerifier::parse_shasums256(content, "tool.tar.gz").unwrap();
        assert_eq!(
            parsed,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
    }

    #[test]
    fn returns_none_for_missing_entry() {
        let content =
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  other.tar.gz";
        assert!(TarVerifier::parse_shasums256(content, "tool.tar.gz").is_none());
    }
}
