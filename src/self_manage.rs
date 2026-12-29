//! Ownership records for installations managed by the standalone installer.
use crate::core::errors::{IiError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Receipt {
    schema: u32,
    db_schema: u32,
    executable: PathBuf,
    version: String,
    sha256: String,
    #[serde(default)]
    assets: Vec<(PathBuf, String)>,
}

fn receipt_path(binary: &Path) -> PathBuf {
    binary.with_file_name(".ii-install.json")
}

fn digest(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}

fn invalid(message: impl Into<String>) -> IiError {
    IiError::InvalidOperation(message.into())
}

fn external_owner(binary: &Path) -> Option<&'static str> {
    use std::process::{Command, Stdio};
    for (command, flag, advice) in [
        ("dpkg-query", "-S", "Use apt to manage this installation"),
        ("rpm", "-qf", "Use the distribution RPM package manager"),
        ("pacman", "-Qo", "Use pacman to manage this installation"),
    ] {
        if Command::new(command)
            .arg(flag)
            .arg(binary)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
        {
            return Some(advice);
        }
    }
    if Command::new("apk")
        .args(["info", "--who-owns"])
        .arg(binary)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    {
        return Some("Use apk to manage this installation");
    }
    None
}

/// Find the native package owning this executable. Only accept an unambiguous
/// package name returned by the package database.
pub fn native_package() -> Result<Option<String>> {
    use std::process::{Command, Stdio};
    let binary = executable()?;
    let path = binary
        .to_str()
        .ok_or_else(|| invalid("Non-UTF8 executable path"))?;
    for (command, args, format) in [
        ("dpkg-query", vec!["-S", path], "dpkg"),
        (
            "rpm",
            vec!["-qf", "--queryformat", "%{NAME}\n", path],
            "name",
        ),
        ("pacman", vec!["-Qoq", path], "name"),
        ("apk", vec!["info", "--who-owns", path], "apk"),
    ] {
        let Ok(output) = Command::new(command)
            .args(args)
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let name = match format {
            "dpkg" => stdout
                .trim()
                .strip_suffix(&format!(": {path}"))
                .map(|s| s.split(':').next().unwrap_or(s)),
            "apk" => stdout
                .trim()
                .strip_prefix(&format!("{path} is owned by "))
                .and_then(|s| s.rsplit_once('-'))
                .and_then(|(s, _)| s.rsplit_once('-'))
                .map(|(s, _)| s),
            _ => Some(stdout.trim()),
        };
        if let Some(name) = name.filter(|s| {
            !s.is_empty()
                && !s.starts_with('-')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+._-".contains(&b))
        }) {
            return Ok(Some(name.to_string()));
        }
        return Err(invalid("Could not determine the native package owning ii"));
    }
    Ok(None)
}

fn require_standalone(binary: &Path) -> Result<()> {
    if let Some(advice) = external_owner(binary) {
        return Err(invalid(advice));
    }
    Ok(())
}

fn executable() -> Result<PathBuf> {
    Ok(std::env::current_exe()?.canonicalize()?)
}

/// Keep standalone installations separate from package-source identities.
/// A receipt can be adopted into a new user's history without changing ownership.
fn record_installation(binary: &Path, version: &str, action: &str) -> Result<()> {
    let config = if binary.starts_with("/usr") || binary.starts_with("/opt") {
        crate::config::Config::system()?
    } else {
        crate::config::Config::new()?
    };
    record_at(&config.db_path, binary, version, action)
}

fn record_at(db_path: &Path, binary: &Path, version: &str, action: &str) -> Result<()> {
    let parent = db_path
        .parent()
        .ok_or_else(|| invalid("Missing history directory"))?;
    fs::create_dir_all(parent)?;
    let mut db = crate::core::db::open(db_path)?;
    db.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(IiError::DatabaseError)?;
    let tx = db.transaction().map_err(IiError::DatabaseError)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS ii_installations (
            executable TEXT PRIMARY KEY, version TEXT NOT NULL, sha256 TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS ii_installation_events (
            id INTEGER PRIMARY KEY, executable TEXT NOT NULL, action TEXT NOT NULL,
            version TEXT NOT NULL, timestamp TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );",
    )
    .map_err(IiError::DatabaseError)?;
    let path = binary
        .to_str()
        .ok_or_else(|| invalid("Non-UTF8 executable path"))?;
    if action == "uninstall" {
        tx.execute("DELETE FROM ii_installations WHERE executable = ?1", [path])
            .map_err(IiError::DatabaseError)?;
    } else {
        tx.execute(
            "INSERT INTO ii_installations(executable, version, sha256) VALUES (?1, ?2, ?3)
             ON CONFLICT(executable) DO UPDATE SET version=excluded.version, sha256=excluded.sha256",
            rusqlite::params![path, version, digest(binary)?],
        ).map_err(IiError::DatabaseError)?;
    }
    tx.execute(
        "INSERT INTO ii_installation_events(executable, action, version) VALUES (?1, ?2, ?3)",
        rusqlite::params![path, action, version],
    )
    .map_err(IiError::DatabaseError)?;
    tx.commit().map_err(IiError::DatabaseError)?;
    Ok(())
}

fn save_with_assets(
    binary: &Path,
    version: &str,
    assets: Vec<(PathBuf, String)>,
    db_schema: u32,
) -> Result<()> {
    let receipt = Receipt {
        schema: 1,
        db_schema,
        executable: binary.to_path_buf(),
        version: version.into(),
        sha256: digest(binary)?,
        assets,
    };
    let data = serde_json::to_vec_pretty(&receipt).map_err(|e| invalid(e.to_string()))?;
    let mut tmp =
        tempfile::NamedTempFile::new_in(binary.parent().ok_or_else(|| invalid("Missing prefix"))?)?;
    use std::io::Write;
    tmp.write_all(&data)?;
    use std::os::unix::fs::PermissionsExt;
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o644))?;
    tmp.as_file().sync_all()?;
    tmp.persist(receipt_path(binary))
        .map_err(|e| IiError::IoError(e.error))?;
    Ok(())
}

fn asset_paths(binary: &Path) -> Vec<PathBuf> {
    let Some(prefix) = binary.parent().and_then(Path::parent) else {
        return vec![];
    };
    [
        "share/man/man1/ii.1",
        "share/bash-completion/completions/ii",
        "share/zsh/site-functions/_ii",
        "share/fish/vendor_completions.d/ii.fish",
    ]
    .iter()
    .map(|p| prefix.join(p))
    .collect()
}

pub fn register(version: &str, with_assets: bool) -> Result<()> {
    let binary = executable()?;
    require_standalone(&binary)?;
    if binary.file_name().and_then(|v| v.to_str()) != Some("ii") {
        return Err(invalid("Expected an installed binary named ii"));
    }
    let mut assets = Vec::new();
    if with_assets {
        for path in asset_paths(&binary) {
            if path.is_file() && !fs::symlink_metadata(&path)?.file_type().is_symlink() {
                let hash = digest(&path)?;
                assets.push((path, hash));
            }
        }
    }
    let previous = fs::read(receipt_path(&binary)).ok();
    save_with_assets(
        &binary,
        version,
        assets,
        crate::core::schema::SCHEMA_VERSION,
    )?;
    if let Err(error) = record_installation(&binary, version, "install") {
        if let Some(data) = previous {
            fs::write(receipt_path(&binary), data)?;
        } else {
            fs::remove_file(receipt_path(&binary))?;
        }
        return Err(error);
    }
    Ok(())
}

fn load(binary: &Path) -> Result<Receipt> {
    require_standalone(binary)?;
    let path = receipt_path(binary);
    if fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(invalid("Refusing symlinked installation receipt"));
    }
    let receipt: Receipt = serde_json::from_slice(&fs::read(path)?)
        .map_err(|e| invalid(format!("Invalid installation receipt: {e}")))?;
    if receipt.schema != 1 || receipt.executable != binary || receipt.sha256 != digest(binary)? {
        return Err(invalid(
            "Installation receipt does not match the running binary; reinstall to repair",
        ));
    }
    Ok(receipt)
}

/// Whether this executable has a valid standalone installation receipt.
/// Package-manager-owned and unregistered binaries are managed externally.
pub fn managed_installation() -> Result<bool> {
    let binary = executable()?;
    if external_owner(&binary).is_some() {
        return Ok(false);
    }
    match fs::symlink_metadata(receipt_path(&binary)) {
        Ok(_) => {
            load(&binary)?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Update standalone ii without prompting for elevation. Check for a newer
/// release before advising how to update a system installation.
pub async fn update_for_all(
    version: &str,
    check: bool,
    dry_run: bool,
    _non_interactive: bool,
) -> Result<()> {
    let binary = executable()?;
    if check || dry_run || crate::security::Security::is_root() {
        return update(version, check, dry_run).await;
    }
    let parent = binary
        .parent()
        .ok_or_else(|| invalid("Missing binary parent"))?;
    use std::os::unix::ffi::OsStrExt;
    let parent_c = std::ffi::CString::new(parent.as_os_str().as_bytes())
        .map_err(|_| invalid("Invalid binary path"))?;
    use std::os::unix::fs::MetadataExt;
    if fs::metadata(&binary)?.uid() == 0 {
        return update_inner(version, false, false, true).await;
    }
    if unsafe { libc::access(parent_c.as_ptr(), libc::W_OK) } == 0 {
        return update(version, false, false).await;
    }
    Err(IiError::PrivilegeError(format!(
        "Cannot write to the ii installation directory: {}",
        parent.display()
    )))
}

fn history_status(binary: &Path) -> &'static str {
    let config = if binary.starts_with("/usr") || binary.starts_with("/opt") {
        crate::config::Config::system()
    } else {
        crate::config::Config::new()
    };
    let Ok(config) = config else {
        return "unavailable";
    };
    let Ok(db) = rusqlite::Connection::open_with_flags(
        config.db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) else {
        return "missing";
    };
    let Some(path) = binary.to_str() else {
        return "unavailable";
    };
    let row: rusqlite::Result<(String, String)> = db.query_row(
        "SELECT version, sha256 FROM ii_installations WHERE executable = ?1",
        [path],
        |row| Ok((row.get(0)?, row.get(1)?)),
    );
    match row {
        Ok((_, hash)) if digest(binary).ok().as_ref() == Some(&hash) => "current",
        Ok(_) => "stale",
        Err(_) => "missing",
    }
}

pub fn info(version: &str, json: bool) -> Result<()> {
    let binary = executable()?;
    let receipt = load(&binary);
    let mut value = match receipt {
        Ok(r) => {
            serde_json::json!({"executable": binary, "running_version": version, "recorded_version": r.version, "owner": "ii", "history_status": history_status(&binary), "prefix": binary.parent().and_then(Path::parent), "scope": if binary.starts_with("/usr") || binary.starts_with("/opt") { "system" } else { "user" }, "target": std::env::consts::ARCH, "update_eligible": !version.contains("-dev")})
        }
        Err(e) => {
            serde_json::json!({"executable": binary, "running_version": version, "owner": "unknown", "target": std::env::consts::ARCH, "update_eligible": false, "reason": e.to_string()})
        }
    };
    value["supported_db_schema"] = serde_json::json!(crate::core::schema::SCHEMA_VERSION);
    if json {
        println!(
            "{}",
            serde_json::to_string(&value).map_err(|e| invalid(e.to_string()))?
        );
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|e| invalid(e.to_string()))?
        );
    }
    Ok(())
}

pub fn uninstall(yes: bool, dry_run: bool, purge: bool) -> Result<()> {
    let binary = executable()?;
    let receipt = load(&binary)?;
    println!(
        "Remove {} and {}",
        binary.display(),
        receipt_path(&binary).display()
    );
    let mut purge_paths = Vec::new();
    if purge {
        // User data can be shared by multiple installations. Require an unambiguous scope.
        let other_copy = std::env::var_os("PATH")
            .into_iter()
            .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
            .map(|dir| dir.join("ii"))
            .filter_map(|path| path.canonicalize().ok())
            .any(|path| path != binary);
        if other_copy {
            return Err(invalid(
                "Another ii installation is on PATH; shared data will be preserved",
            ));
        }
        let config = crate::config::Config::new()?;
        use std::os::unix::fs::MetadataExt;
        for path in [
            config.root_dir,
            config.cache_dir,
            config
                .db_path
                .parent()
                .ok_or_else(|| invalid("Missing data directory"))?
                .to_path_buf(),
        ] {
            if !path.exists() {
                continue;
            }
            let meta = fs::symlink_metadata(&path)?;
            if !meta.is_dir()
                || meta.file_type().is_symlink()
                || meta.uid() != crate::infra::unix::real_uid()
            {
                return Err(invalid(format!(
                    "Cannot verify ownership of {}",
                    path.display()
                )));
            }
            println!("Purge user data: {}", path.display());
            purge_paths.push(path);
        }
    }
    if dry_run {
        return Ok(());
    }
    if !yes
        && !crate::cli::prompts::Prompt::new("Continue uninstalling ii?")
            .confirm()
            .unwrap_or(false)
    {
        println!("Uninstall cancelled.");
        return Ok(());
    }
    for (path, hash) in &receipt.assets {
        if !asset_paths(&binary).contains(path)
            || fs::symlink_metadata(path)?.file_type().is_symlink()
            || digest(path)? != *hash
        {
            return Err(invalid(format!(
                "Owned asset changed or is outside the prefix: {}",
                path.display()
            )));
        }
    }
    let parent = binary
        .parent()
        .ok_or_else(|| invalid("Missing binary parent"))?;
    if parent.join(".ii-update-journal.json").exists() {
        return Err(invalid(
            "Recover the interrupted update before uninstalling",
        ));
    }
    let previous = parent.join(".ii-previous");
    let previous_receipt = parent.join(".ii-previous.json");
    let mut remove_backup = false;
    if previous.exists() || previous_receipt.exists() {
        for path in [&previous, &previous_receipt] {
            if fs::symlink_metadata(path)?.file_type().is_symlink() {
                return Err(invalid("Refusing symlinked backup"));
            }
        }
        let old: Receipt = serde_json::from_slice(&fs::read(&previous_receipt)?)
            .map_err(|e| invalid(e.to_string()))?;
        if old.executable != binary || old.sha256 != digest(&previous)? {
            return Err(invalid("Previous installation was modified"));
        }
        remove_backup = true;
    }
    record_installation(&binary, &receipt.version, "uninstall")?;
    for (path, _) in receipt.assets {
        fs::remove_file(path)?;
    }
    fs::remove_file(&binary)?;
    fs::remove_file(receipt_path(&binary))?;
    if remove_backup {
        fs::remove_file(previous)?;
        fs::remove_file(previous_receipt)?;
    }
    for path in purge_paths {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

fn operation(error: impl std::fmt::Display) -> IiError {
    IiError::PackageOperationFailed(error.to_string())
}

fn release_asset(release: &crate::app::git::GitRelease) -> Result<&crate::app::git::GitAsset> {
    select_asset(
        release,
        std::env::consts::ARCH,
        &crate::backends::native::detect::Distro::detect_simple(),
    )
}

fn select_asset<'a>(
    release: &'a crate::app::git::GitRelease,
    arch: &str,
    distro: &str,
) -> Result<&'a crate::app::git::GitAsset> {
    let suffix = match distro {
        "arch" | "manjaro" | "endeavouros" => "arch",
        "debian" | "ubuntu" | "linuxmint" | "pop" => "debian",
        "fedora" | "rhel" | "centos" | "rocky" | "alma" => "fedora",
        "opensuse" | "sles" => "opensuse",
        _ => "linux",
    };
    for kind in [suffix, "linux"] {
        let name = format!("ii-{}-{arch}-{kind}.tar.gz", release.version);
        let matches: Vec<_> = release.assets.iter().filter(|a| a.name == name).collect();
        if matches.len() > 1 {
            return Err(invalid("Ambiguous release asset"));
        }
        if let Some(asset) = matches.first() {
            return Ok(asset);
        }
    }
    Err(invalid(
        "No compatible ii release asset for this architecture",
    ))
}

pub async fn update(version: &str, check: bool, dry_run: bool) -> Result<()> {
    update_inner(version, check, dry_run, false).await
}

fn show_update_notice(current: &str, available: &str, needs_privileges: bool) {
    let out = crate::cli::output::Output::new();
    out.header("ii update available");
    out.key_value("Installed", current);
    out.key_value("Available", available);
    if needs_privileges {
        out.hint("Install update", "sudo ii update ii");
    } else {
        out.hint("Install update", "ii update ii");
    }
}

async fn update_inner(
    version: &str,
    check: bool,
    dry_run: bool,
    needs_privileges: bool,
) -> Result<()> {
    use crate::app::git::UpdateChecker;
    use crate::app::tar::installer::TarInstaller;
    use crate::core::history::{compare_versions, VersionCompare};
    use crate::infra::download::Downloader;
    use std::process::Command;
    let binary = executable()?;
    let installed = load(&binary)?;
    if version.contains("-dev") {
        return Err(invalid(
            "Development builds cannot be replaced automatically",
        ));
    }
    let checker = UpdateChecker::new(std::time::Duration::from_secs(300))?;
    let latest = checker
        .check_latest("https://github.com/davidson-nathan/ii", false)
        .await?;
    if latest.release.prerelease
        || compare_versions(
            version.trim_start_matches('v'),
            latest.version.trim_start_matches('v'),
        ) != VersionCompare::Greater
    {
        if !needs_privileges {
            println!("ii is up to date or the release is older ({version})");
        }
        if !needs_privileges && !check && !dry_run && history_status(&binary) != "current" {
            record_installation(&binary, &installed.version, "reconcile")?;
        }
        return Ok(());
    }
    if needs_privileges {
        show_update_notice(version, &latest.version, true);
        return Ok(());
    }
    let asset = release_asset(&latest.release)?;
    if check {
        use std::os::unix::fs::MetadataExt;
        let needs_privileges =
            !crate::security::Security::is_root() && fs::metadata(&binary)?.uid() == 0;
        show_update_notice(version, &latest.version, needs_privileges);
        return Ok(());
    }
    println!(
        "Update {version} to {} using {} at {}",
        latest.version,
        asset.name,
        binary.display()
    );
    if check || dry_run {
        return Ok(());
    }
    let sums = latest
        .release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS")
        .ok_or_else(|| IiError::VerificationFailed("Missing SHA256SUMS".into()))?;
    let mut downloader = Downloader::new();
    let signature = latest
        .release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.ed25519")
        .ok_or_else(|| IiError::VerificationFailed("Missing release signature".into()))?;
    let verification = tempfile::tempdir()?;
    let manifest_path = verification.path().join("SHA256SUMS");
    let signature_path = verification.path().join("SHA256SUMS.ed25519");
    downloader
        .download_with_progress(&sums.download_url, &manifest_path)
        .await
        .map_err(operation)?;
    downloader
        .download_with_progress(&signature.download_url, &signature_path)
        .await
        .map_err(operation)?;
    let manifest = fs::read(&manifest_path)?;
    let signature = fs::read(&signature_path)?;
    crate::release_verify::verify_manifest(&latest.version, &manifest, &signature)
        .map_err(IiError::VerificationFailed)?;
    let manifest = std::str::from_utf8(&manifest)
        .map_err(|_| IiError::VerificationFailed("Invalid checksum manifest".into()))?;
    let checksum = crate::release_verify::checksum(manifest, &asset.name)
        .map_err(IiError::VerificationFailed)?;
    let parent = binary
        .parent()
        .ok_or_else(|| invalid("Missing binary parent"))?;
    if parent.join(".ii-update-journal.json").exists() {
        return Err(invalid(
            "Interrupted update detected. Run ii self-rollback before updating.",
        ));
    }
    let lock_path = parent.join(".ii-update.lock");
    let lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)?;
    struct Lock(PathBuf);
    impl Drop for Lock {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _lock = Lock(lock_path);
    drop(lock);
    load(&binary)?;
    let stage = tempfile::tempdir_in(parent)?;
    let archive = stage.path().join("release.tar.gz");
    downloader
        .download_and_verify_with_progress(&asset.download_url, &archive, &checksum)
        .await
        .map_err(operation)?;
    let extracted = stage.path().join("extract");
    fs::create_dir(&extracted)?;
    TarInstaller::new()
        .extract(&archive, &extracted)
        .map_err(operation)?;
    let staged = extracted.join("ii");
    let metadata = fs::symlink_metadata(&staged)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(invalid("Invalid staged binary"));
    }
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))?;
    let output = Command::new(&staged).arg("--version").output()?;
    let reported = String::from_utf8_lossy(&output.stdout);
    if !output.status.success()
        || reported
            .split_whitespace()
            .last()
            .map(|v| v.trim_start_matches('v'))
            != Some(latest.version.trim_start_matches('v'))
    {
        return Err(invalid("Staged binary version does not match release"));
    }
    let target_db_schema = Command::new(&staged)
        .args(["self-info", "--json"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| serde_json::from_slice::<serde_json::Value>(&output.stdout).ok())
        .and_then(|info| info["supported_db_schema"].as_u64())
        .and_then(|version| u32::try_from(version).ok())
        .ok_or_else(|| invalid("Staged binary did not report its database schema"))?;
    let backup = parent.join(".ii-previous");
    let backup_receipt = parent.join(".ii-previous.json");
    if backup.exists() || backup_receipt.exists() {
        for path in [&backup, &backup_receipt] {
            if fs::symlink_metadata(path)?.file_type().is_symlink() {
                return Err(invalid("Refusing symlinked backup"));
            }
        }
        let previous: Receipt = serde_json::from_slice(&fs::read(&backup_receipt)?)
            .map_err(|e| invalid(e.to_string()))?;
        if previous.executable != binary || previous.sha256 != digest(&backup)? {
            return Err(invalid(
                "Existing backup is modified; preserve it before updating",
            ));
        }
        fs::remove_file(&backup)?;
        fs::remove_file(&backup_receipt)?;
    }
    fs::copy(&binary, &backup)?;
    fs::copy(receipt_path(&binary), &backup_receipt)?;
    let journal = parent.join(".ii-update-journal.json");
    let journal_data = serde_json::to_vec(&serde_json::json!({"new_sha256": digest(&staged)?}))
        .map_err(|e| invalid(e.to_string()))?;
    let mut journal_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&journal)?;
    use std::io::Write;
    journal_file.write_all(&journal_data)?;
    journal_file.sync_all()?;
    fs::rename(&staged, &binary)?;
    if let Err(error) =
        save_with_assets(&binary, &latest.version, installed.assets, target_db_schema)
    {
        fs::rename(&backup, &binary)?;
        fs::remove_file(&journal)?;
        return Err(error);
    }
    if let Err(error) = record_installation(&binary, &latest.version, "update") {
        fs::rename(&backup, &binary)?;
        fs::copy(&backup_receipt, receipt_path(&binary))?;
        fs::remove_file(&journal)?;
        return Err(error);
    }
    fs::remove_file(&journal)?;
    println!("Your databases are upgraded automatically when this version of ii opens them.");
    println!(
        "Updated ii. Previous binary retained at {}",
        backup.display()
    );
    Ok(())
}

pub fn rollback(yes: bool, dry_run: bool) -> Result<()> {
    let binary = executable()?;
    require_standalone(&binary)?;
    let parent = binary
        .parent()
        .ok_or_else(|| invalid("Missing binary parent"))?;
    let journal = parent.join(".ii-update-journal.json");
    if load(&binary).is_err() {
        let data: serde_json::Value =
            serde_json::from_slice(&fs::read(&journal)?).map_err(|e| invalid(e.to_string()))?;
        if data["new_sha256"].as_str() != Some(digest(&binary)?.as_str()) {
            return Err(invalid(
                "Current binary does not match the recovery journal",
            ));
        }
    }
    let previous = parent.join(".ii-previous");
    let previous_receipt = parent.join(".ii-previous.json");
    if fs::symlink_metadata(&previous)?.file_type().is_symlink()
        || fs::symlink_metadata(&previous_receipt)?
            .file_type()
            .is_symlink()
    {
        return Err(invalid("Refusing symlinked backup"));
    }
    let receipt: Receipt = serde_json::from_slice(&fs::read(&previous_receipt)?)
        .map_err(|e| invalid(e.to_string()))?;
    if receipt.schema != 1 || receipt.executable != binary || receipt.sha256 != digest(&previous)? {
        return Err(invalid("Previous installation failed verification"));
    }
    let config = crate::config::Config::new()?;
    let selected_schema = if config.db_path.is_file() {
        let version = crate::core::db::migrations::inspect(&config.db_path)?;
        let supported = receipt.db_schema;
        if version > supported {
            return Err(invalid(format!("Previous ii cannot read database schema {version}. Use the current ii to preview and perform a supported database downgrade before rollback.")));
        }
        Some(version)
    } else {
        None
    };
    println!("Restore {} to {}", receipt.version, binary.display());
    if dry_run
        || (!yes
            && !crate::cli::prompts::Prompt::new("Continue rollback?")
                .confirm()
                .unwrap_or(false))
    {
        return Ok(());
    }
    let staged = tempfile::NamedTempFile::new_in(parent)?;
    fs::copy(&previous, staged.path())?;
    staged
        .persist(&binary)
        .map_err(|e| IiError::IoError(e.error))?;
    save_with_assets(&binary, &receipt.version, receipt.assets, receipt.db_schema)?;
    if selected_schema == Some(crate::core::schema::SCHEMA_VERSION)
        && receipt.db_schema >= crate::core::schema::SCHEMA_VERSION
    {
        if let Err(error) = record_installation(&binary, &receipt.version, "rollback") {
            eprintln!("Warning: rollback completed, but installation history could not be recorded: {error}");
        }
    } else {
        println!("Installation history was not changed to preserve the older database schema.");
    }
    if journal.exists() {
        fs::remove_file(journal)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_selection_rejects_wrong_arch_and_duplicates() {
        use crate::app::git::{GitAsset, GitRelease};
        let asset = GitAsset::from_name_and_url(
            "ii-v1.2.0-x86_64-linux.tar.gz".into(),
            "https://example.com/a".into(),
            1,
        );
        let mut release = GitRelease {
            version: "v1.2.0".into(),
            name: None,
            prerelease: false,
            assets: vec![asset.clone()],
        };
        assert!(select_asset(&release, "x86_64", "ubuntu").is_ok());
        assert!(select_asset(&release, "aarch64", "ubuntu").is_err());
        release.assets.push(asset);
        assert!(select_asset(&release, "x86_64", "ubuntu").is_err());
    }

    #[test]
    fn checksum_manifest_requires_unique_exact_entry() {
        use crate::app::tar::verifier::TarVerifier;
        let hash = "a".repeat(64);
        let manifest = format!("{hash}  ./ii.tar.gz");
        assert_eq!(
            TarVerifier::parse_shasums256(&manifest, "ii.tar.gz"),
            Some(hash.clone())
        );
        assert!(TarVerifier::parse_shasums256(
            &format!("{manifest}\n{hash}  ii.tar.gz"),
            "ii.tar.gz"
        )
        .is_none());
    }

    #[test]
    fn history_reconciles_and_records_events_transactionally() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("ii");
        let db_path = dir.path().join("history.db");
        fs::write(&binary, b"one").unwrap();
        record_at(&db_path, &binary, "v1", "install").unwrap();
        fs::write(&binary, b"two").unwrap();
        record_at(&db_path, &binary, "v2", "update").unwrap();
        let db = rusqlite::Connection::open(&db_path).unwrap();
        let version: String = db
            .query_row("SELECT version FROM ii_installations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, "v2");
        record_at(&db_path, &binary, "v2", "uninstall").unwrap();
        let events: i64 = db
            .query_row("SELECT COUNT(*) FROM ii_installation_events", [], |r| {
                r.get(0)
            })
            .unwrap();
        let installed: i64 = db
            .query_row("SELECT COUNT(*) FROM ii_installations", [], |r| r.get(0))
            .unwrap();
        assert_eq!((events, installed), (3, 0));
    }

    #[test]
    fn receipt_rejects_modified_binary() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("ii");
        fs::write(&binary, b"original").unwrap();
        save_with_assets(&binary, "v1.0.0", vec![], 2).unwrap();
        assert_eq!(load(&binary).unwrap().version, "v1.0.0");
        assert_eq!(load(&binary).unwrap().db_schema, 2);
        fs::write(&binary, b"modified").unwrap();
        assert!(load(&binary).is_err());
    }

    #[test]
    fn receipt_rejects_other_executable() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("ii");
        fs::write(&binary, b"binary").unwrap();
        save_with_assets(&binary, "v1.0.0", vec![], 2).unwrap();
        let other = dir.path().join("other");
        fs::write(&other, b"binary").unwrap();
        assert!(load(&other).is_err());
    }
}
