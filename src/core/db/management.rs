//! Database selection and explicit maintenance commands.
use super::{migrations, user_version};
use crate::cli::DbAction;
use crate::core::{
    errors::{IiError, Result},
    schema::SCHEMA_VERSION,
};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn err(s: impl Into<String>) -> IiError {
    IiError::InvalidOperation(s.into())
}

#[derive(Default, Serialize, Deserialize)]
struct Registry {
    active: Option<String>,
    databases: BTreeMap<String, PathBuf>,
}

fn read_registry(root: &Path) -> Result<Registry> {
    let path = root.join("databases.json");
    match fs::read(&path) {
        Ok(data) => serde_json::from_slice(&data)
            .map_err(|e| err(format!("Invalid {}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
        Err(e) => Err(e.into()),
    }
}

fn save_registry(root: &Path, registry: &Registry) -> Result<()> {
    use std::io::Write;
    fs::create_dir_all(root)?;
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    tmp.write_all(&serde_json::to_vec_pretty(registry).map_err(|e| err(e.to_string()))?)?;
    tmp.as_file().sync_all()?;
    tmp.persist(root.join("databases.json"))
        .map_err(|e| IiError::IoError(e.error))?;
    Ok(())
}

pub fn resolve(root: &Path, default: &Path, name: Option<&str>) -> Result<PathBuf> {
    if name == Some("standard") {
        return Ok(default.to_path_buf());
    }
    let registry = read_registry(root)?;
    match name.or(registry.active.as_deref()) {
        Some(name) => {
            let path = registry
                .databases
                .get(name)
                .ok_or_else(|| err(format!("Unknown database {name}")))?;
            if !path.is_file() {
                return Err(err(format!("Database missing: {}", path.display())));
            }
            Ok(path.clone())
        }
        None => Ok(default.to_path_buf()),
    }
}

fn list(root: &Path, standard: &Path, requested: Option<&str>, json: bool) -> Result<()> {
    let registry = read_registry(root)?;
    let default = registry.active.as_deref().unwrap_or("standard");
    let active = requested.unwrap_or(default);
    if active != "standard" && !registry.databases.contains_key(active) {
        return Err(err(format!("Unknown database {active}")));
    }
    let mut entries = vec![serde_json::json!({
        "name": "standard", "path": standard.to_string_lossy(), "exists": standard.is_file(),
        "active": active == "standard", "default": default == "standard"
    })];
    for (name, path) in &registry.databases {
        entries.push(serde_json::json!({
            "name": name, "path": path.to_string_lossy(), "exists": path.is_file(),
            "active": active == name, "default": default == name
        }));
    }
    if json {
        println!(
            "{}",
            serde_json::json!({"active": active, "default": default, "databases": entries})
        );
    } else {
        println!("Active: {active}\nDefault: {default}");
        for entry in entries {
            let name = entry["name"].as_str().unwrap_or_default();
            let path = entry["path"].as_str().unwrap_or_default();
            let mut labels = Vec::new();
            if entry["active"] == true {
                labels.push("active");
            }
            if entry["default"] == true {
                labels.push("default");
            }
            if entry["exists"] == false {
                labels.push("file missing");
            }
            if labels.is_empty() {
                labels.push("registered");
            }
            println!("{name}: {path} [{}]", labels.join(", "));
        }
    }
    Ok(())
}

fn restore_candidate(source: &Path, index: usize) -> Result<PathBuf> {
    let stem = source
        .file_stem()
        .ok_or_else(|| err("Backup must have a file name"))?;
    let mut name = stem.to_os_string();
    if index == 0 {
        name.push(".restored");
    } else {
        name.push(format!(".restored-{index}"));
    }
    if let Some(ext) = source.extension() {
        name.push(".");
        name.push(ext);
    }
    Ok(source.with_file_name(name))
}

fn restore(source: &Path, destination: Option<&Path>, dry_run: bool) -> Result<()> {
    if migrations::inspect(source)? > SCHEMA_VERSION {
        return Err(err("Backup requires newer ii"));
    }
    let parent = destination
        .unwrap_or(source)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let available = |path: &Path| -> Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
            Err(e) => Err(e.into()),
        }
    };
    let choose = || -> Result<PathBuf> {
        if let Some(path) = destination {
            if !available(path)? {
                return Err(err("Restore destination already exists"));
            }
            return Ok(path.to_path_buf());
        }
        for index in 0..10_000 {
            let path = restore_candidate(source, index)?;
            if available(&path)? {
                return Ok(path);
            }
        }
        Err(err("No free restore destination; provide --to"))
    };
    let mut target = choose()?;
    if dry_run {
        println!("Would restore {} to {}", source.display(), target.display());
        return Ok(());
    }
    // Stage in the destination directory. Linking publishes the complete
    // snapshot atomically without replacing an existing file or symlink.
    let stage = tempfile::Builder::new()
        .prefix("ii-restore-")
        .tempdir_in(parent)?;
    let snapshot = stage.path().join("snapshot.db");
    migrations::snapshot(source, &snapshot)?;
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&snapshot, fs::Permissions::from_mode(0o600))?;
    fs::File::open(&snapshot)?.sync_all()?;
    loop {
        match fs::hard_link(&snapshot, &target) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && destination.is_none() => {
                target = choose()?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(err("Restore destination already exists"));
            }
            Err(e) => return Err(e.into()),
        }
    }
    println!("Restored {} to {}", source.display(), target.display());
    Ok(())
}

fn confirm(path: &Path, to: u32, from: u32, count: i64) -> Result<bool> {
    use std::io::{self, Write};
    if !std::io::IsTerminal::is_terminal(&io::stdin()) {
        return Err(err("Downgrade requires an interactive terminal"));
    }
    eprintln!("WARNING — PERMANENT DATA LOSS. Downgrading {} from {from} to {to} discards {count} verification records. Upgrading again cannot recover them.", path.display());
    eprint!("Continue reviewing this downgrade? [y/N] ");
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    if !matches!(line.trim(), "y" | "Y") {
        return Ok(false);
    }
    let phrase = format!(
        "DOWNGRADE {} FROM {from} TO {to}",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    eprintln!("WARNING — PERMANENT DATA LOSS of {count} records. A backup will be created before conversion.");
    eprint!("Type {phrase}: ");
    io::stderr().flush()?;
    line.clear();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim() == phrase)
}

fn count_evidence(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT count(*) FROM operation_verifications", [], |r| {
        r.get(0)
    })
    .map_err(IiError::DatabaseError)
}

fn preview_upgrade(path: &Path) -> Result<String> {
    let version = migrations::inspect(path)?;
    if version > SCHEMA_VERSION {
        return Err(err(format!(
            "{} uses schema {version}; this ii supports {SCHEMA_VERSION}",
            path.display()
        )));
    }
    Ok(format!("schema {version} -> {SCHEMA_VERSION}"))
}

pub fn run(
    action: &DbAction,
    root: &Path,
    path: &Path,
    standard: &Path,
    requested: Option<&str>,
    dry_run: bool,
) -> Result<()> {
    match action {
        DbAction::Status { json } => {
            let version = if path.exists() {
                Some(migrations::inspect(path)?)
            } else {
                None
            };
            let value = serde_json::json!({"path": path, "version": version, "supported": SCHEMA_VERSION,
                "compatible": version.map(|v| v <= SCHEMA_VERSION).unwrap_or(true)});
            if *json {
                println!("{value}");
            } else {
                println!("{}", serde_json::to_string_pretty(&value).unwrap());
            }
        }
        DbAction::List { json } => list(root, path, requested, *json)?,
        DbAction::Add { name, path } | DbAction::Create { name, path } => {
            if name.is_empty()
                || name == "standard"
                || !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(err(
                    "Use an alphanumeric database name with optional - or _",
                ));
            }
            let mut registry = read_registry(root)?;
            if registry.databases.contains_key(name) {
                return Err(err("Database name already registered"));
            }
            if dry_run {
                println!("Would register {name}: {}", path.display());
                return Ok(());
            }
            if matches!(action, DbAction::Create { .. }) {
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)?;
                migrations::open(path)?;
            }
            let absolute = path.canonicalize()?;
            if migrations::inspect(&absolute)? > SCHEMA_VERSION {
                return Err(err("Unsupported database version"));
            }
            if registry.databases.values().any(|p| p == &absolute) {
                return Err(err("Database already registered"));
            }
            registry.databases.insert(name.clone(), absolute);
            save_registry(root, &registry)?;
        }
        DbAction::Use { name } => {
            let mut registry = read_registry(root)?;
            if name == "standard" {
                registry.active = None;
            } else {
                let selected = registry
                    .databases
                    .get(name)
                    .ok_or_else(|| err("Unknown database"))?;
                if migrations::inspect(selected)? > SCHEMA_VERSION {
                    return Err(err("Database requires a newer ii"));
                }
                registry.active = Some(name.clone());
            }
            println!(
                "Selection: {} -> {name}",
                read_registry(root)?.active.as_deref().unwrap_or("standard")
            );
            if !dry_run {
                save_registry(root, &registry)?;
            }
        }
        DbAction::Upgrade {
            dry_run: preview,
            all,
        } => {
            if *all {
                let registry = read_registry(root)?;
                let mut failures = Vec::new();
                let mut databases = Vec::new();
                if standard.is_file() {
                    databases.push(("standard".to_string(), standard.to_path_buf()));
                }
                databases.extend(registry.databases);
                let mut seen = std::collections::BTreeSet::new();
                for (name, selected) in databases {
                    if let Ok(canonical) = selected.canonicalize() {
                        if !seen.insert(canonical) {
                            continue;
                        }
                    }
                    let result = if !selected.is_file() {
                        Err(err("Database missing"))
                    } else if dry_run || *preview {
                        preview_upgrade(&selected)
                            .map(|description| println!("{name}: {description}"))
                    } else {
                        migrations::upgrade(&selected)
                    };
                    if let Err(e) = result {
                        failures.push(format!("{name}: {e}"));
                    }
                }
                if !failures.is_empty() {
                    return Err(err(failures.join("\n")));
                }
                return Ok(());
            }
            if dry_run || *preview {
                if path.exists() {
                    println!("{}: {}", path.display(), preview_upgrade(path)?);
                } else {
                    println!("{}: create schema {SCHEMA_VERSION}", path.display());
                }
            } else {
                migrations::upgrade(path)?;
            }
        }
        DbAction::Backup { path: dest } => {
            if dry_run {
                println!("Backup to {}", dest.display());
            } else {
                migrations::snapshot(path, dest)?;
            }
        }
        DbAction::Restore { path: source, to } => restore(source, to.as_deref(), dry_run)?,
        DbAction::Downgrade {
            to,
            dry_run: preview,
        } => {
            let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(IiError::DatabaseError)?;
            let from = user_version(&conn)?;
            if from != 2 || *to != 1 {
                return Err(err("Only schema 2 to 1 is supported"));
            }
            let count = count_evidence(&conn)?;
            println!(
                "{}: {from} -> {to}. Lose {count} operation verification records.",
                path.display()
            );
            drop(conn);
            if dry_run || *preview || !confirm(path, *to, from, count)? {
                return Ok(());
            }
            let mut conn = Connection::open(path).map_err(IiError::DatabaseError)?;
            conn.busy_timeout(std::time::Duration::from_secs(5))
                .map_err(IiError::DatabaseError)?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(IiError::DatabaseError)?;
            if user_version(&tx)? != from || count_evidence(&tx)? != count {
                return Err(err("Database changed; review downgrade again"));
            }
            let dir = tempfile::Builder::new()
                .prefix("ii-downgrade-")
                .tempdir_in(path.parent().unwrap_or(Path::new(".")))?;
            migrations::snapshot(path, &dir.path().join("before.db"))?;
            let saved = dir.keep();
            eprintln!("Backup: {}", saved.join("before.db").display());
            let hold = migrations::hold_path(path);
            fs::write(&hold, b"Explicit schema downgrade to 1")?;
            tx.execute_batch("DROP TABLE operation_verifications; PRAGMA user_version=1;")
                .map_err(IiError::DatabaseError)?;
            tx.commit().map_err(IiError::DatabaseError)?;
        }
    }
    Ok(())
}
