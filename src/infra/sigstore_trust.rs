//! On-demand Sigstore TUF trust management.
use sigstore_trust_root::{TrustedRoot, TufConfig, SIGSTORE_PRODUCTION_TRUSTED_ROOT};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

const CACHE_AGE: Duration = Duration::from_secs(24 * 60 * 60);

fn cache_dir() -> Result<PathBuf, String> {
    dirs::cache_dir()
        .map(|p| p.join("ii/sigstore"))
        .ok_or_else(|| "Cannot locate Sigstore cache".into())
}

fn fresh(dir: &std::path::Path) -> bool {
    std::fs::metadata(dir.join("last-refresh"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < CACHE_AGE)
}

// The upstream client revalidates cached metadata against its embedded
// bootstrap root on every offline load. The marker is only a scheduling hint.
fn load(dir: PathBuf, offline: bool) -> Result<TrustedRoot, String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    if offline && !dir.join("tuf").exists() {
        return Err("No cached TUF metadata".into());
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| e.to_string())?;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("refresh.lock"))
        .map_err(|e| e.to_string())?;
    // The file is kept open until the TUF operation finishes.
    if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let config = TufConfig::production().with_cache_dir(dir.join("tuf"));
    let config = if offline {
        config.offline()
    } else {
        let client = sigstore_trust_root::reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?;
        config.with_http_client(client)
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime
        .block_on(TrustedRoot::from_tuf(config))
        .map_err(|e| e.to_string())
}

fn fetch(dir: PathBuf, offline: bool) -> Result<TrustedRoot, String> {
    // Verification can be invoked from an existing Tokio runtime.
    std::thread::spawn(move || load(dir, offline))
        .join()
        .map_err(|_| "Sigstore trust worker failed".to_string())?
}

#[cfg(test)]
pub fn root() -> Result<TrustedRoot, String> {
    TrustedRoot::from_json(SIGSTORE_PRODUCTION_TRUSTED_ROOT).map_err(|e| e.to_string())
}

#[cfg(not(test))]
pub fn root() -> Result<TrustedRoot, String> {
    let dir = cache_dir()?;
    let offline = std::env::var_os("II_SIGSTORE_OFFLINE").is_some();
    if offline {
        if !dir.join("tuf").exists() {
            return TrustedRoot::from_json(SIGSTORE_PRODUCTION_TRUSTED_ROOT)
                .map_err(|e| e.to_string());
        }
        return fetch(dir, true);
    }
    if fresh(&dir) {
        if let Ok(root) = fetch(dir.clone(), true) {
            return Ok(root);
        }
    }
    match refresh_at(&dir) {
        Ok(root) => Ok(root),
        Err(error) => {
            fetch(dir, true).map_err(|_| format!("Sigstore trust refresh failed: {error}"))
        }
    }
}

fn refresh_at(dir: &std::path::Path) -> Result<TrustedRoot, String> {
    let root = fetch(dir.to_owned(), false)?;
    // A failed marker write merely causes another refresh next time.
    if let Ok(marker) = tempfile::NamedTempFile::new_in(dir) {
        let _ = marker.persist(dir.join("last-refresh"));
    }
    Ok(root)
}

pub fn status() -> Result<(), String> {
    let dir = cache_dir()?;
    println!("Sigstore cache: {}", dir.display());
    println!("Refresh interval: 24 hours");
    println!("Refresh due: {}", !fresh(&dir));
    match fetch(dir, true) {
        Ok(_) => println!("Cached TUF metadata: valid"),
        Err(_) => println!("Cached TUF metadata: unavailable or expired"),
    }
    Ok(())
}

pub fn refresh() -> Result<(), String> {
    refresh_at(&cache_dir()?).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_hint_never_substitutes_for_authenticated_metadata() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!fresh(dir.path()));
        std::fs::write(dir.path().join("last-refresh"), b"").unwrap();
        assert!(fresh(dir.path()));
        assert!(load(dir.path().to_owned(), true).is_err());
    }
}
