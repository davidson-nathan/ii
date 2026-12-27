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
        if self.insecure {
            tracing::warn!("Proceeding without artifact verification (--insecure): {source}");
            return Ok(None);
        }
        Err(IiError::MissingVerification {
            source: source.into(),
            hint: "Provide --checksum <SHA256> or explicitly use --insecure.".into(),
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
    if options.checksum.is_some() {
        return options.expected(&asset.name, None);
    }
    let sidecar = release
        .assets
        .iter()
        .find(|a| a.name == format!("{}.sha256", asset.name))
        .or_else(|| {
            release.assets.iter().find(|a| {
                matches!(
                    a.name.as_str(),
                    "SHASUMS256.txt" | "SHA256SUMS" | "CHECKSUMS"
                )
            })
        });
    let discovered = if let Some(sidecar) = sidecar {
        let text = downloader.download_to_string(&sidecar.download_url).await?;
        let checksum = if sidecar.name == format!("{}.sha256", asset.name) {
            parse_checksum(text.trim()).ok().or_else(|| {
                crate::app::tar::verifier::TarVerifier::parse_shasums256(&text, &asset.name)
            })
        } else {
            crate::app::tar::verifier::TarVerifier::parse_shasums256(&text, &asset.name)
        };
        Some(checksum.ok_or_else(|| {
            IiError::IntegrityError(format!(
                "No valid SHA256 for {} in {}",
                asset.name, sidecar.name
            ))
        })?)
    } else {
        None
    };
    options.expected(&asset.name, discovered)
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
