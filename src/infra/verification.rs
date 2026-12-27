//! Verification policy for externally downloaded artifacts.
use std::path::Path;

use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;

#[derive(Debug, Clone, Default)]
pub struct VerificationOptions {
    pub insecure: bool,
    pub checksum: Option<String>,
}

pub fn parse_checksum(value: &str) -> std::result::Result<String, String> {
    let value = value.trim().strip_prefix("sha256:").unwrap_or(value.trim());
    if value.len() != 64 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("expected a 64-digit SHA256 checksum".into());
    }
    Ok(value.to_ascii_lowercase())
}

impl VerificationOptions {
    pub fn expected(&self, source: &str, discovered: Option<String>) -> Result<Option<String>> {
        if let (Some(explicit), Some(found)) = (&self.checksum, &discovered) {
            if parse_checksum(explicit).map_err(IiError::ValidationError)?
                != parse_checksum(found).map_err(IiError::ValidationError)?
            {
                return Err(IiError::IntegrityError(
                    "provided checksum disagrees with repository checksum".into(),
                ));
            }
        }
        if let Some(value) = self.checksum.as_ref().or(discovered.as_ref()) {
            return parse_checksum(value)
                .map(Some)
                .map_err(IiError::ValidationError);
        }
        Err(IiError::MissingVerification {
            source: source.into(),
            hint: "Provide a trusted --checksum <SHA256>.".into(),
        })
    }
}

/// Check cached files as well as newly downloaded files before use.
pub fn verify_file(path: &Path, expected: Option<&str>) -> Result<()> {
    if let Some(expected) = expected {
        let computed = Downloader::new().compute_sha256(path)?;
        if computed != expected {
            return Err(IiError::IntegrityError(format!(
                "SHA256 mismatch for {}",
                path.display()
            )));
        }
    }
    Ok(())
}

pub async fn download(
    downloader: &mut Downloader,
    url: &str,
    path: &Path,
    expected: Option<&str>,
) -> Result<()> {
    match expected {
        Some(checksum) => downloader.download_and_verify(url, path, checksum).await,
        None => downloader.download_with_progress(url, path).await,
    }
}

/// Resolve an explicitly named release checksum. A listed but invalid sidecar
/// is an error, even if the caller otherwise permits unverified downloads.
pub async fn release_checksum(
    options: &VerificationOptions,
    release: &crate::app::git::GitRelease,
    asset: &crate::app::git::GitAsset,
    downloader: &mut Downloader,
) -> Result<Option<String>> {
    // A checksum hosted beside an unsigned archive is not an independent trust anchor.
    // Require an explicit digest unless a configured signing key authenticates the manifest.
    let official = asset
        .download_url
        .starts_with("https://github.com/nathansandev/ii/releases/download/");
    if !official && std::env::var_os("II_RELEASE_SIGNING_KEY").is_none() {
        let checksum = options.expected(&asset.name, None)?;
        eprintln!(
            "{}: checksum verification only; publisher signature was not verified.",
            asset.name
        );
        return Ok(checksum);
    }
    let key = if official {
        None
    } else {
        let key_path = std::env::var_os("II_RELEASE_SIGNING_KEY").unwrap();
        let key_text = std::fs::read_to_string(key_path)?;
        let key_text = key_text.trim();
        if key_text.len() != 64 || !key_text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(IiError::VerificationFailed(
                "Expected a 32-byte hex Ed25519 public key".into(),
            ));
        }
        Some(
            (0..32)
                .map(|i| u8::from_str_radix(&key_text[i * 2..i * 2 + 2], 16).unwrap())
                .collect::<Vec<_>>(),
        )
    };
    let manifest = release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS")
        .ok_or_else(|| IiError::VerificationFailed("Missing signed SHA256SUMS".into()))?;
    let signature = release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.ed25519")
        .ok_or_else(|| IiError::VerificationFailed("Missing release signature".into()))?;
    let temp = tempfile::tempdir()?;
    let manifest_path = temp.path().join("manifest");
    let signature_path = temp.path().join("signature");
    downloader
        .download(&manifest.download_url, &manifest_path)
        .await?;
    downloader
        .download(&signature.download_url, &signature_path)
        .await?;
    let bytes = std::fs::read(manifest_path)?;
    let sig = std::fs::read(signature_path)?;
    let verified = match key {
        Some(key) => crate::release_verify::verify_with_key(&release.version, &bytes, &sig, &key),
        None => crate::release_verify::verify_manifest(&release.version, &bytes, &sig),
    };
    verified.map_err(IiError::VerificationFailed)?;
    let manifest = std::str::from_utf8(&bytes)
        .map_err(|_| IiError::VerificationFailed("Invalid signed manifest".into()))?;
    let digest = crate::release_verify::checksum(manifest, &asset.name)
        .map_err(IiError::VerificationFailed)?;
    options.expected(&asset.name, Some(digest))
}

pub fn validate_asset_name(name: &str) -> Result<()> {
    let path = Path::new(name);
    if name.is_empty()
        || path.file_name().and_then(|n| n.to_str()) != Some(name)
        || name == "."
        || name == ".."
        || name.contains('\\')
    {
        return Err(IiError::IntegrityError("invalid release asset name".into()));
    }
    Ok(())
}

/// Evidence captured before an artifact is installed.
#[derive(Debug, Clone)]
pub struct Provenance {
    pub verified_key_fingerprint: Option<String>,
    pub expected_checksum: Option<String>,
    pub computed_checksum: String,
}

impl Provenance {
    pub fn from_file(
        path: &Path,
        expected: Option<&str>,
        fingerprint: Option<String>,
    ) -> Result<Self> {
        let computed_checksum = Downloader::new().compute_sha256(path)?;
        if expected.is_some_and(|value| value != computed_checksum) {
            return Err(IiError::IntegrityError(format!(
                "SHA256 mismatch for {}",
                path.display()
            )));
        }
        Ok(Self {
            verified_key_fingerprint: fingerprint,
            expected_checksum: expected.map(str::to_owned),
            computed_checksum,
        })
    }
}

/// Keep a downloaded artifact private until the caller finishes installing it.
pub struct PreparedArtifact {
    pub path: String,
    pub provenance: Option<Provenance>,
    _temp: Option<tempfile::TempDir>,
}

pub async fn prepare_artifact(
    options: &VerificationOptions,
    source: &str,
    filename: &str,
    expected: Option<String>,
    fingerprint: Option<String>,
) -> Result<PreparedArtifact> {
    if !source.starts_with("https://") && !source.starts_with("http://") {
        return Ok(PreparedArtifact {
            path: source.into(),
            provenance: None,
            _temp: None,
        });
    }
    validate_asset_name(filename)?;
    let checksum = options.expected(source, expected)?;
    let temp = tempfile::Builder::new().prefix("ii-verified-").tempdir()?;
    let path = temp.path().join(filename);
    download(&mut Downloader::new(), source, &path, checksum.as_deref()).await?;
    let provenance = Provenance::from_file(&path, checksum.as_deref(), fingerprint)?;
    Ok(PreparedArtifact {
        path: path.to_string_lossy().into_owned(),
        provenance: Some(provenance),
        _temp: Some(temp),
    })
}
