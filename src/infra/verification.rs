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
        if self.insecure {
            if self.checksum.is_some() {
                return Err(IiError::ValidationError(
                    "--checksum conflicts with --insecure".into(),
                ));
            }
            if official_url(source) {
                return Err(IiError::VerificationFailed(
                    "Official ii releases require verification".into(),
                ));
            }
            eprintln!(
                "Warning: --insecure skips SHA-256 and publisher verification for this download."
            );
            return Ok(None);
        }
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
            origin: source.into(),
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
        Some(checksum) => {
            downloader
                .download_and_verify_with_progress(url, path, checksum)
                .await
        }
        None => downloader.download_with_progress(url, path).await,
    }
}

use super::publisher_signatures::PublisherSignature;
use super::trust;
use crate::app::git::{GitAsset, GitRelease};

fn official_url(source: &str) -> bool {
    url::Url::parse(source).is_ok_and(|u| {
        u.host_str() == Some("github.com")
            && u.path()
                .to_ascii_lowercase()
                .starts_with("/davidson-nathan/ii/releases/")
    })
}
fn failure(e: impl ToString) -> IiError {
    IiError::VerificationFailed(e.to_string())
}
fn manifest_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "sha256sums" | "sha256sums.txt" | "shasums256.txt" | "checksums.txt" | "checksums"
    )
}
fn manifest_digest(text: &str, name: &str) -> Result<Option<String>> {
    let mut digest = None;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(hash) = fields.next() else { continue };
        let Some(file) = fields.next() else { continue };
        if file.trim_start_matches('*').trim_start_matches("./") != name {
            continue;
        }
        if fields.next().is_some() || digest.is_some() {
            return Err(failure("Ambiguous checksum entry"));
        }
        digest = Some(parse_checksum(hash).map_err(failure)?);
    }
    Ok(digest)
}
fn asset_named<'a>(release: &'a GitRelease, name: &str) -> Result<Option<&'a GitAsset>> {
    let mut assets = release.assets.iter().filter(|a| a.name == name);
    let first = assets.next();
    if assets.next().is_some() {
        return Err(failure(format!("Duplicate release asset {name}")));
    }
    Ok(first)
}
async fn metadata(url: &str) -> Result<Vec<u8>> {
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("metadata");
    Downloader::new()
        .with_max_download_bytes(8 * 1024 * 1024)
        .download_with_progress(url, &file)
        .await?;
    Ok(std::fs::read(file)?)
}
async fn discover(release: &GitRelease, asset: &GitAsset) -> Result<Option<String>> {
    if let Some(digest) = asset.digest.as_deref().filter(|v| v.starts_with("sha256:")) {
        return parse_checksum(digest).map(Some).map_err(failure);
    }
    let side = format!("{}.sha256", asset.name);
    if let Some(a) = asset_named(release, &side)? {
        let text = String::from_utf8(metadata(&a.download_url).await?).map_err(failure)?;
        if let Ok(hash) = parse_checksum(&text) {
            return Ok(Some(hash));
        }
        return manifest_digest(&text, &asset.name)?
            .map(Some)
            .ok_or_else(|| failure("Invalid SHA-256 sidecar"));
    }
    for a in release.assets.iter().filter(|a| manifest_name(&a.name)) {
        let text = String::from_utf8(metadata(&a.download_url).await?).map_err(failure)?;
        if let Some(hash) = manifest_digest(&text, &asset.name)? {
            return Ok(Some(hash));
        }
    }
    Ok(None)
}
fn extensions(key: &PublisherSignature) -> &'static [&'static str] {
    match key {
        PublisherSignature::Minisign { .. } => &["minisig"],
        PublisherSignature::Gpg { .. } => &["asc", "sig", "gpg"],
        PublisherSignature::Sigstore { .. } => &["sigstore.json", "sigstore"],
    }
}
fn verified_by(
    keys: &[PublisherSignature],
    data: &[u8],
    sig: &[u8],
    suffix: &str,
) -> Result<String> {
    for key in keys.iter().filter(|k| extensions(k).contains(&suffix)) {
        if key.verify(data, sig).is_ok() {
            return trust::fingerprint(key);
        }
    }
    Err(failure(
        "Publisher signature invalid or signed by an untrusted key",
    ))
}
fn warn_unsigned(detected: bool) {
    if detected {
        eprintln!("Warning: signature detected without a trusted publisher. Checking SHA-256 only.")
    } else {
        eprintln!("Warning: checking SHA-256 only. Publisher identity is unverified.")
    }
}

pub async fn verify_download(
    config: &crate::Config,
    url: &str,
    path: &Path,
    appimage: bool,
) -> Result<Option<String>> {
    verify_download_from(config, url, url, path, appimage).await
}

/// Keep the original publisher scope when a rolling download redirects to a CDN.
pub async fn verify_download_from(
    config: &crate::Config,
    source: &str,
    url: &str,
    path: &Path,
    appimage: bool,
) -> Result<Option<String>> {
    if config.verification.insecure {
        if official_url(url) || official_url(source) {
            return Err(failure("Official ii releases require verification"));
        }
        return Ok(None);
    }
    if official_url(url) {
        let parsed = url::Url::parse(url).map_err(failure)?;
        let parts: Vec<_> = parsed.path().split('/').collect();
        if parts.len() != 7 || parts[4] != "download" {
            return Err(failure("Use an official tagged ii release URL"));
        }
        let base = parsed.join("./").map_err(failure)?;
        let data = metadata(base.join("SHA256SUMS").map_err(failure)?.as_str()).await?;
        let sig = metadata(base.join("SHA256SUMS.ed25519").map_err(failure)?.as_str()).await?;
        crate::release_verify::verify_manifest(parts[5], &data, &sig).map_err(failure)?;
        let hash =
            crate::release_verify::checksum(std::str::from_utf8(&data).map_err(failure)?, parts[6])
                .map_err(failure)?;
        verify_file(path, Some(&hash))?;
        return Ok(Some(crate::release_verify::PUBLIC_KEY_HEX.into()));
    }
    let (strict, keys) = trust::resolve(config, &[source, url])?;
    let embedded = if appimage {
        super::appimage_signature::verify_if_configured(path)?
    } else {
        None
    };
    if keys.is_empty() {
        if embedded.is_none() {
            if strict {
                return Err(failure("Strict mode requires a trusted publisher"));
            }
            if url.starts_with("http") {
                warn_unsigned(false)
            }
        }
        return Ok(embedded);
    }
    let mut side = url::Url::parse(url).map_err(failure)?;
    let base = side.path().to_string();
    if std::fs::metadata(path)?.len() > 512 * 1024 * 1024 {
        return Err(failure("Signed artifact exceeds 512 MiB"));
    }
    let mut tried = std::collections::HashSet::new();
    for ext in keys.iter().flat_map(extensions) {
        if !tried.insert(ext) {
            continue;
        }
        side.set_path(&format!("{base}.{ext}"));
        let sig = match metadata(side.as_str()).await {
            Err(IiError::DownloadFailed(msg)) if msg.starts_with("HTTP 404 ") => continue,
            result => result?,
        };
        return verified_by(&keys, &std::fs::read(path)?, &sig, ext).map(Some);
    }
    Err(failure("Trusted publisher signature missing"))
}

pub async fn release_checksum(
    options: &VerificationOptions,
    release: &GitRelease,
    asset: &GitAsset,
    _downloader: &mut Downloader,
) -> Result<Option<String>> {
    let config = crate::Config {
        verification: options.clone(),
        ..Default::default()
    };
    let (checksum, _, pending) = resolve_release(&config, release, asset, "").await?;
    if pending.is_some() {
        return Err(failure("Detached signature requires artifact verification"));
    }
    Ok(checksum)
}

type ReleaseCheck = (
    Option<String>,
    Option<String>,
    Option<(Vec<PublisherSignature>, Vec<u8>, String)>,
);
async fn resolve_release(
    config: &crate::Config,
    release: &GitRelease,
    asset: &GitAsset,
    repo: &str,
) -> Result<ReleaseCheck> {
    let options = &config.verification;
    let official = official_url(&asset.download_url)
        || repo.eq_ignore_ascii_case("https://github.com/davidson-nathan/ii/");
    if !official && options.insecure {
        return Ok((options.expected(&asset.download_url, None)?, None, None));
    }
    let (strict, keys) = if official {
        (true, vec![])
    } else {
        trust::resolve(config, &[repo, &asset.download_url])?
    };
    let legacy = std::env::var_os("II_RELEASE_SIGNING_KEY");
    if official || (keys.is_empty() && legacy.is_some()) {
        let sums =
            asset_named(release, "SHA256SUMS")?.ok_or_else(|| failure("Missing SHA256SUMS"))?;
        let signature = asset_named(release, "SHA256SUMS.ed25519")?
            .ok_or_else(|| failure("Missing Ed25519 signature"))?;
        let bytes = metadata(&sums.download_url).await?;
        let sig = metadata(&signature.download_url).await?;
        let pin = if official {
            crate::release_verify::verify_manifest(&release.version, &bytes, &sig)
                .map_err(failure)?;
            crate::release_verify::PUBLIC_KEY_HEX.to_owned()
        } else {
            let hex = std::fs::read_to_string(legacy.unwrap())?;
            let hex = parse_checksum(&hex).map_err(failure)?;
            let key: Vec<_> = (0..64)
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            crate::release_verify::verify_with_key(&release.version, &bytes, &sig, &key)
                .map_err(failure)?;
            hex
        };
        let hash = crate::release_verify::checksum(
            std::str::from_utf8(&bytes).map_err(failure)?,
            &asset.name,
        )
        .map_err(failure)?;
        let checked = VerificationOptions {
            insecure: false,
            checksum: options.checksum.clone(),
        };
        return Ok((checked.expected(&asset.name, Some(hash))?, Some(pin), None));
    }
    if !keys.is_empty() {
        for file in release
            .assets
            .iter()
            .filter(|a| manifest_name(&a.name))
            .chain(std::iter::once(asset))
        {
            for ext in keys.iter().flat_map(extensions) {
                if let Some(side) = asset_named(release, &format!("{}.{ext}", file.name))? {
                    let sig = metadata(&side.download_url).await?;
                    if file.name == asset.name {
                        let hash =
                            options.expected(&asset.name, discover(release, asset).await?)?;
                        return Ok((hash, None, Some((keys.clone(), sig, ext.to_string()))));
                    }
                    let data = metadata(&file.download_url).await?;
                    let pin = verified_by(&keys, &data, &sig, ext)?;
                    let hash =
                        manifest_digest(std::str::from_utf8(&data).map_err(failure)?, &asset.name)?
                            .ok_or_else(|| failure("Signed manifest lacks asset checksum"))?;
                    return Ok((options.expected(&asset.name, Some(hash))?, Some(pin), None));
                }
            }
        }
        return Err(failure("Trusted publisher signature missing"));
    }
    let embedded = matches!(asset.format, crate::app::git::AssetFormat::AppImage)
        && std::env::var_os("II_APPIMAGE_SIGNING_KEY").is_some();
    if strict && !embedded {
        return Err(failure("Strict mode requires a trusted publisher"));
    }
    let hash = options.expected(&asset.name, discover(release, asset).await?)?;
    if !embedded {
        warn_unsigned(release.assets.iter().any(|a| {
            [
                ".asc",
                ".sig",
                ".gpg",
                ".minisig",
                ".ed25519",
                ".sigstore",
                ".sigstore.json",
            ]
            .iter()
            .any(|s| a.name.ends_with(s))
        }))
    }
    Ok((hash, None, None))
}

pub async fn git_download(
    config: &crate::Config,
    release: &GitRelease,
    asset: &GitAsset,
    repo: &str,
    path: &Path,
    downloader: &mut Downloader,
) -> Result<Provenance> {
    let (hash, mut pin, detached) = resolve_release(config, release, asset, repo).await?;
    downloader
        .download_with_size_hint(&asset.download_url, path, hash.as_deref(), asset.size)
        .await?;
    if let Some((keys, sig, ext)) = detached {
        if std::fs::metadata(path)?.len() > 512 * 1024 * 1024 {
            return Err(failure("Signed artifact exceeds 512 MiB"));
        }
        pin = Some(verified_by(&keys, &std::fs::read(path)?, &sig, &ext)?);
    }
    if hash.is_some() && matches!(asset.format, crate::app::git::AssetFormat::AppImage) {
        pin = super::appimage_signature::verify_if_configured(path)?.or(pin);
    }
    Provenance::from_file(path, hash.as_deref(), pin)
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
    config: &crate::Config,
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
    let checksum = config.verification.expected(source, expected)?;
    let temp = tempfile::Builder::new().prefix("ii-verified-").tempdir()?;
    let path = temp.path().join(filename);
    download(&mut Downloader::new(), source, &path, checksum.as_deref()).await?;
    let verified = verify_download(config, source, &path, false).await?;
    let provenance = Provenance::from_file(
        &path,
        checksum.as_deref(),
        if config.verification.insecure {
            None
        } else {
            verified.or(fingerprint)
        },
    )?;
    Ok(PreparedArtifact {
        path: path.to_string_lossy().into_owned(),
        provenance: Some(provenance),
        _temp: Some(temp),
    })
}

#[cfg(test)]
mod adaptive_tests {
    use super::*;
    #[test]
    fn checksums_match_only_exact_unambiguous_names() {
        let hash = "a".repeat(64);
        let text = format!("{hash}  ./tool\n");
        assert_eq!(manifest_digest(&text, "tool").unwrap(), Some(hash));
        assert_eq!(manifest_digest(&text, "other").unwrap(), None);
        assert!(manifest_digest(&text.repeat(2), "tool").is_err());
    }
    #[tokio::test]
    async fn git_digest_strict_and_bypass_are_scoped() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = crate::Config {
            root_dir: dir.path().to_owned(),
            ..Default::default()
        };
        let mut asset =
            GitAsset::from_name_and_url("tool".into(), "https://example.org/tool".into(), 1);
        asset.digest = Some(format!("sha256:{}", "b".repeat(64)));
        let release = GitRelease {
            version: "v1".into(),
            name: None,
            prerelease: false,
            assets: vec![],
        };
        assert_eq!(
            resolve_release(&cfg, &release, &asset, "").await.unwrap().0,
            Some("b".repeat(64))
        );
        trust::run(
            &cfg,
            trust::Action::Mode {
                mode: trust::Mode::Strict,
            },
            true,
            true,
        )
        .unwrap();
        assert!(resolve_release(&cfg, &release, &asset, "").await.is_err());
        cfg.verification.insecure = true;
        assert!(resolve_release(&cfg, &release, &asset, "")
            .await
            .unwrap()
            .0
            .is_none());
        assert!(resolve_release(
            &cfg,
            &release,
            &asset,
            "https://github.com/davidson-nathan/ii/"
        )
        .await
        .is_err());
        assert!(cfg
            .verification
            .expected("https://example.org/tool", Some("invalid".into()))
            .unwrap()
            .is_none());
    }
    #[tokio::test]
    async fn cached_download_respects_strict_and_explicit_bypass() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = crate::Config {
            root_dir: dir.path().to_owned(),
            ..Default::default()
        };
        let path = dir.path().join("tool");
        std::fs::write(&path, b"data").unwrap();
        let url = "https://example.org/tool";
        assert!(verify_download(&cfg, url, &path, true)
            .await
            .unwrap()
            .is_none());
        trust::run(
            &cfg,
            trust::Action::Mode {
                mode: trust::Mode::Strict,
            },
            true,
            true,
        )
        .unwrap();
        assert!(verify_download(&cfg, url, &path, false).await.is_err());
        cfg.verification.insecure = true;
        assert!(verify_download(&cfg, url, &path, true)
            .await
            .unwrap()
            .is_none());
    }
}
