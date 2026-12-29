//! Language lifecycle operations. Filesystem changes are staged before database commits.
use super::adapter::Artifact;
use super::store::LanguageRecord;
use super::{archives, catalog, environment, slots, store, LanguageTarget};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, OperationDetails, OperationMetaBuilder};
use crate::core::source::PackageSource;
use std::fs;
use std::path::{Path, PathBuf};

fn fail(message: impl Into<String>) -> IiError {
    IiError::InvalidOperation(message.into())
}

pub fn parse(value: &str) -> Result<LanguageTarget> {
    LanguageTarget::parse(value).map_err(fail)
}

fn check_scope(config: &Config, target: &LanguageTarget) -> Result<()> {
    let spec = catalog::find(&target.ecosystem).ok_or_else(|| fail("unknown language"))?;
    if spec.system_only && !target.system {
        return Err(fail("this toolchain requires --system"));
    }
    if target.system != environment::system_root(config) {
        return Err(fail("language scope does not match configuration"));
    }
    if target.system && !crate::security::Security::is_root() {
        return Err(IiError::PrivilegeError(
            "system language operations require root".into(),
        ));
    }
    Ok(())
}

fn base(config: &Config, name: &str) -> PathBuf {
    environment::root(config).join(name)
}

fn slot_name(target: &LanguageTarget, version: &str) -> Result<String> {
    let value = target.slot.as_deref().unwrap_or(version);
    super::target::validate_version(value).map_err(fail)?;
    if matches!(value, "current" | "bin" | "." | "..") {
        return Err(fail("reserved language slot"));
    }
    Ok(value.into())
}

fn current(base: &Path) -> Result<Option<PathBuf>> {
    let path = base.join("current");
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_symlink() => Ok(Some(fs::read_link(path)?)),
        Ok(_) => Err(fail("current is not an ii-managed link")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn switch(base: &Path, old: Option<&str>, new: Option<&str>, binaries: &[String]) -> Result<()> {
    let actual = current(base)?;
    if actual.as_deref() != old.map(Path::new) {
        return Err(fail("current link has been changed outside ii"));
    }
    let bin = base.join("bin");
    fs::create_dir_all(&bin)?;
    for name in binaries {
        if name.contains('/') || name == "." || name == ".." {
            return Err(fail("invalid executable name"));
        }
        let link = bin.join(name);
        let expected = PathBuf::from("../current/bin").join(name);
        match fs::symlink_metadata(&link) {
            Ok(meta) if meta.file_type().is_symlink() && fs::read_link(&link)? == expected => (),
            Ok(_) => {
                return Err(fail(format!(
                    "unmanaged executable collision: {}",
                    link.display()
                )))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    // Remove only links with the exact target created by ii. A version may
    // expose fewer tools than the previously selected version.
    let mut stale = Vec::new();
    for entry in fs::read_dir(&bin)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if (new.is_none() || !binaries.contains(&name))
            && entry.file_type()?.is_symlink()
            && fs::read_link(entry.path())? == PathBuf::from("../current/bin").join(&name)
        {
            stale.push(entry.path());
        }
    }
    if let Some(new) = new {
        slots::replace_link(&base.join("current"), Path::new(new))?;
        for name in binaries {
            let link = bin.join(name);
            if fs::symlink_metadata(&link).is_err() {
                slots::replace_link(&link, &PathBuf::from("../current/bin").join(name))?;
            }
        }
    } else if old.is_some() {
        fs::remove_file(base.join("current"))?;
    }
    for link in stale {
        fs::remove_file(link)?;
    }
    Ok(())
}

pub(super) fn record_history(
    history: &History,
    action: Action,
    record: &LanguageRecord,
) -> Result<()> {
    history.record_with_meta(
        action,
        &record.target.ecosystem,
        true,
        OperationMetaBuilder::new(PackageSource::Language)
            .slot(&record.slot)
            .version(&record.artifact.version)
            .details(OperationDetails::Language(record.clone()))
            .build(),
    )?;
    Ok(())
}

fn confirm_source_build(
    config: &Config,
    target: &LanguageTarget,
    prompt: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    if !config.dry_run()
        && matches!(
            target.provider,
            super::OfficialProvider::Cpython
                | super::OfficialProvider::Php
                | super::OfficialProvider::Perl
                | super::OfficialProvider::Ruby
        )
    {
        let confirmed = crate::cli::prompts::Prompt::new(format!(
            "Build {} from verified upstream source using its configure and make scripts?",
            target.ecosystem
        ))
        .default_no()
        .ask_behavior(prompt)?;
        if !confirmed {
            return Err(IiError::AbortedByUser);
        }
    }
    Ok(())
}

pub async fn install(
    config: &Config,
    history: &History,
    mut target: LanguageTarget,
    prompt: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    check_scope(config, &target)?;
    config.policy.check_package(&target.ecosystem)?;
    if target.component == super::LanguageComponent::PackageManager {
        match target.package_manager {
            // npm is delivered and removed with its Node.js runtime.
            Some(super::PackageManagerId::Npm) => {
                target.component = super::LanguageComponent::Runtime;
            }
            Some(super::PackageManagerId::Pnpm) => (),
            _ => {
                return Err(IiError::UnsupportedOperation(
                    "the selected package manager has no installation adapter yet".into(),
                ))
            }
        }
    }
    if target.provider == super::OfficialProvider::Native {
        return super::native::install(config, history, target, prompt, true).await;
    }
    let spec = catalog::find(&target.ecosystem).ok_or_else(|| fail("unknown language"))?;
    let adapter = archives::resolve(&target)?;
    confirm_source_build(config, &target, prompt)?;
    if config.dry_run() {
        crate::cli::output::info(format!(
            "Would install {} using {}",
            target.ecosystem,
            adapter.identity()
        ));
        return Ok(());
    }
    if target.package_manager == Some(super::PackageManagerId::Pnpm) {
        let records = store::list(&history.db, Some("node"))?;
        let existing = records.iter().find(|(r, default)| {
            target.version.as_deref().map_or(*default, |v| {
                r.artifact.version == v || r.artifact.version.starts_with(&format!("{v}."))
            })
        });
        if let Some((record, _)) = existing {
            return set_pnpm(config, history, record, Some("latest"), true).await;
        }
    }
    crate::cli::output::info(format!(
        "Resolving {} {}...",
        target.ecosystem,
        target.version.as_deref().unwrap_or("latest")
    ));
    let artifact = adapter.resolve_version(&target, spec).await?;
    install_artifact(config, history, target, artifact, true).await
}

pub async fn install_artifact(
    config: &Config,
    history: &History,
    target: LanguageTarget,
    artifact: Artifact,
    log: bool,
) -> Result<()> {
    install_with_archive(config, history, target, artifact, log, None).await
}

async fn install_with_archive(
    config: &Config,
    history: &History,
    target: LanguageTarget,
    artifact: Artifact,
    log: bool,
    local_archive: Option<&Path>,
) -> Result<()> {
    check_scope(config, &target)?;
    let spec = catalog::find(&target.ecosystem).ok_or_else(|| fail("unknown language"))?;
    let adapter = archives::resolve(&target)?;
    super::target::validate_version(&artifact.version).map_err(fail)?;
    let slot = slot_name(&target, &artifact.version)?;
    if store::exists(&history.db, &target.ecosystem, &slot)? {
        return Err(IiError::LanguageAlreadyInstalled(format!(
            "{}@{slot}",
            target.ecosystem
        )));
    }
    let root = base(config, &target.ecosystem);
    config.policy.check_path(&root)?;
    let destination = root.join(&slot);
    if fs::symlink_metadata(&destination).is_ok() {
        return Err(fail("language slot path already exists"));
    }
    let records = store::list(&history.db, Some(&target.ecosystem))?;
    let old = records
        .iter()
        .find(|(_, d)| *d)
        .map(|(r, _)| r.slot.as_str());
    if current(&root)?.as_deref() != old.map(Path::new) {
        return Err(fail("current link has been changed outside ii"));
    }
    fs::create_dir_all(&root)?;
    let temp = tempfile::tempdir_in(&root)?;
    let filename = &artifact.archive_name;
    if Path::new(filename).file_name().and_then(|s| s.to_str()) != Some(filename.as_str()) {
        return Err(fail("invalid archive name"));
    }
    let archive = temp.path().join(filename);
    if let Some(local) = local_archive {
        crate::cli::output::info(format!("Copying and verifying {filename}..."));
        super::integrity::official_url(&artifact.url, spec)?;
        super::integrity::validate_sha256(&artifact.sha256)?;
        fs::copy(local, &archive)?;
        crate::app::tar::verifier::TarVerifier::new()
            .verify(&archive, &artifact.sha256)
            .map_err(|e| IiError::VerificationFailed(e.to_string()))?;
    } else {
        crate::cli::output::info(format!("Downloading {filename}..."));
        archives::download(&artifact, spec, &archive).await?;
    }
    let staged = temp.path().join("slot");
    if target.provider == super::OfficialProvider::Rustup {
        crate::cli::output::info(format!("Installing {} toolchain...", target.ecosystem));
        archives::install_rustup(&staged, &archive, &artifact.version).await?;
    } else if matches!(
        target.provider,
        super::OfficialProvider::Cpython
            | super::OfficialProvider::Php
            | super::OfficialProvider::Perl
            | super::OfficialProvider::Ruby
    ) {
        crate::cli::output::info(format!("Extracting {} source...", target.ecosystem));
        let source = temp.path().join("source");
        slots::extract(&archive, &source)?;
        crate::cli::output::info(format!("Building {} from source...", target.ecosystem));
        super::source_build::build(target.provider, &source, &destination, temp.path(), &staged)
            .await?;
    } else if target.provider == super::OfficialProvider::Dotnet {
        crate::cli::output::info(format!("Extracting {}...", target.ecosystem));
        slots::extract_flat(&archive, &staged)?;
        fs::create_dir(staged.join("bin"))?;
        std::os::unix::fs::symlink("../dotnet", staged.join("bin/dotnet"))?;
    } else if artifact.archive_name.ends_with(".zip") {
        crate::cli::output::info(format!("Extracting {}...", target.ecosystem));
        slots::extract_zip(&archive, &staged)?;
        if target.provider == super::OfficialProvider::Kotlin {
            use std::os::unix::fs::PermissionsExt;
            let file = staged.join("bin/kotlinc");
            let mode = fs::metadata(&file)?.permissions().mode();
            fs::set_permissions(file, fs::Permissions::from_mode(mode | 0o111))?;
        }
    } else {
        crate::cli::output::info(format!("Extracting {}...", target.ecosystem));
        slots::extract(&archive, &staged)?;
    }
    let executable = staged.join("bin").join(adapter.executable());
    if !executable.is_file() {
        return Err(fail("archive lacks expected executable"));
    }
    use std::os::unix::fs::PermissionsExt;
    if fs::metadata(&executable)?.permissions().mode() & 0o111 == 0 {
        return Err(fail("runtime is not executable"));
    }
    let pnpm_version = if target.package_manager == Some(super::PackageManagerId::Pnpm) {
        Some(install_pnpm(&staged, temp.path(), "latest").await?)
    } else {
        None
    };
    let mut binaries = Vec::new();
    for entry in fs::read_dir(staged.join("bin"))? {
        let entry = entry?;
        if entry.path().is_file() {
            binaries.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    binaries.sort();
    crate::cli::output::info(format!("Indexing installed {} files...", target.ecosystem));
    let inventory = slots::inventory(&staged)?;
    let record = LanguageRecord {
        target: target.clone(),
        artifact,
        slot: slot.clone(),
        inventory,
        binaries,
        pnpm_version,
        native_owned: vec![],
        native_baseline: vec![],
        environment: {
            let mut vars = super::environment::variables(config, &target.ecosystem);
            vars.push((
                "PATH".into(),
                root.join("bin").to_string_lossy().into_owned(),
            ));
            vars
        },
    };
    fs::rename(&staged, &destination)?;
    let result = (|| {
        let tx = history.db.unchecked_transaction()?;
        store::save(&history.db, &record, &destination, old.is_none())?;
        if old.is_none() {
            switch(&root, None, Some(&slot), &record.binaries)?;
        }
        if log {
            record_history(history, Action::Install, &record)?;
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = result {
        // Only undo paths created by this installation.
        if old.is_none() && current(&root).ok().flatten().as_deref() == Some(Path::new(&slot)) {
            let _ = switch(&root, Some(&slot), None, &record.binaries);
        }
        let _ = fs::rename(&destination, temp.path().join("rollback"));
        return Err(error);
    }
    crate::cli::output::success(format!(
        "Installed {} {} in {}",
        record.target.ecosystem,
        record.artifact.version,
        destination.display()
    ));
    crate::cli::output::info(format!("Add to PATH: {}", root.join("bin").display()));
    Ok(())
}

pub fn select(config: &Config, history: &History, name: &str, version: &str) -> Result<()> {
    select_internal(config, history, name, version, true)
}

fn select_internal(
    config: &Config,
    history: &History,
    name: &str,
    version: &str,
    log: bool,
) -> Result<()> {
    let mut target = parse(name)?;
    target.system = environment::system_root(config);
    check_scope(config, &target)?;
    super::target::validate_version(version).map_err(fail)?;
    let records = store::list(&history.db, Some(&target.ecosystem))?;
    let (selected, _) = records
        .iter()
        .find(|(r, _)| r.slot == version || r.artifact.version == version)
        .ok_or_else(|| IiError::LanguageNotInstalled(format!("{}@{version}", target.ecosystem)))?;
    let old = records.iter().find(|(_, d)| *d).map(|(r, _)| r);
    if old.is_some_and(|r| r.slot == selected.slot) {
        crate::cli::output::info(format!(
            "{}@{} is already selected.",
            target.ecosystem, selected.slot
        ));
        return Ok(());
    }
    if config.dry_run() {
        crate::cli::output::info(format!(
            "Would select {}@{}",
            target.ecosystem, selected.slot
        ));
        return Ok(());
    }
    let root = base(config, &target.ecosystem);
    let native = selected.target.provider == super::OfficialProvider::Native;
    let tx = history.db.unchecked_transaction()?;
    store::set_default(&history.db, &target.ecosystem, &selected.slot)?;
    if !native {
        switch(
            &root,
            old.map(|r| r.slot.as_str()),
            Some(&selected.slot),
            &selected.binaries,
        )?;
    }
    let result = (|| {
        if log {
            if let Some(before) = old {
                history.record_with_meta(
                    Action::Update,
                    &target.ecosystem,
                    true,
                    OperationMetaBuilder::new(PackageSource::Language)
                        .slot(&selected.slot)
                        .details(OperationDetails::LanguageSwitch {
                            before: before.clone(),
                            after: selected.clone(),
                        })
                        .build(),
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = result {
        if !native {
            let _ = switch(
                &root,
                Some(&selected.slot),
                old.map(|r| r.slot.as_str()),
                &selected.binaries,
            );
        }
        return Err(error);
    }
    crate::cli::output::success(format!("Selected {}@{}", target.ecosystem, selected.slot));
    Ok(())
}

pub fn remove(config: &Config, history: &History, target: LanguageTarget, log: bool) -> Result<()> {
    check_scope(config, &target)?;
    if target.component == super::LanguageComponent::PackageManager
        && target.package_manager != Some(super::PackageManagerId::Pnpm)
    {
        return Err(IiError::UnsupportedOperation(
            "this component cannot be removed independently of its runtime".into(),
        ));
    }
    let records = store::list(&history.db, Some(&target.ecosystem))?;
    let (record, default) = records
        .iter()
        .find(|(r, d)| {
            target
                .version
                .as_deref()
                .map_or(*d, |v| v == r.slot || v == r.artifact.version)
        })
        .ok_or_else(|| {
            IiError::LanguageNotInstalled(format!(
                "{}{}",
                target.ecosystem,
                target
                    .version
                    .as_ref()
                    .map(|v| format!("@{v}"))
                    .unwrap_or_default()
            ))
        })?;
    if target.component == super::LanguageComponent::PackageManager
        && target.package_manager == Some(super::PackageManagerId::Pnpm)
    {
        return remove_pnpm(config, history, record, log);
    }
    let root = base(config, &target.ecosystem);
    let path = root.join(&record.slot);
    crate::cli::output::info(format!(
        "Checking files for {}@{} before removal...",
        target.ecosystem, record.slot
    ));
    if fs::symlink_metadata(&path)?.file_type().is_symlink()
        || slots::inventory(&path)? != record.inventory
    {
        return Err(fail(
            "runtime has untracked or modified files; refusing removal",
        ));
    }
    if config.dry_run() {
        crate::cli::output::info(format!("Would remove {}@{}", target.ecosystem, record.slot));
        return Ok(());
    }
    if *default && current(&root)?.as_deref() != Some(Path::new(&record.slot)) {
        return Err(fail("current link has been changed outside ii"));
    }
    let temp = tempfile::tempdir_in(&root)?;
    let saved = temp.path().join("removed");
    fs::rename(&path, &saved)?;
    let result = (|| {
        let tx = history.db.unchecked_transaction()?;
        store::delete(&history.db, &target.ecosystem, &record.slot)?;
        if *default {
            switch(&root, Some(&record.slot), None, &record.binaries)?;
        }
        if log {
            record_history(history, Action::Remove, record)?;
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::rename(saved, path);
        if *default && current(&root).ok().flatten().is_none() {
            let _ = switch(&root, None, Some(&record.slot), &record.binaries);
        }
        return Err(error);
    }
    crate::cli::output::success(format!("Removed {}@{}", target.ecosystem, record.slot));
    Ok(())
}

pub fn paths(config: &Config, history: &History) -> Result<Vec<PathBuf>> {
    let mut result = Vec::new();
    for (scope, record) in shell_defaults(config, history)? {
        if record.target.provider != super::OfficialProvider::Native {
            result.push(base(&scope, &record.target.ecosystem).join("bin"));
        }
    }
    Ok(result)
}

/// Read system defaults when available, then prefer the user's defaults.
fn shell_defaults(config: &Config, history: &History) -> Result<Vec<(Config, LanguageRecord)>> {
    let mut defaults = std::collections::BTreeMap::new();
    if config.mode == crate::config::ConfigMode::User {
        let db_path = PathBuf::from("/var/lib/ii/ii.db");
        if db_path != config.db_path && db_path.is_file() {
            if let Ok(db) = rusqlite::Connection::open_with_flags(
                &db_path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            ) {
                if let Ok(records) = store::list(&db, None) {
                    let mut system = config.clone();
                    system.db_path = db_path;
                    for (record, default) in records {
                        if default {
                            defaults
                                .insert(record.target.ecosystem.clone(), (system.clone(), record));
                        }
                    }
                }
            }
        }
    }
    for (record, default) in store::list(&history.db, None)? {
        if default {
            defaults.insert(record.target.ecosystem.clone(), (config.clone(), record));
        }
    }
    Ok(defaults.into_values().collect())
}

pub async fn execute(
    config: &Config,
    history: &History,
    name: &str,
    args: &[String],
) -> Result<()> {
    let target = parse(name)?;
    let records = store::list(&history.db, Some(&target.ecosystem))?;
    let (record, _) = records
        .iter()
        .find(|(r, d)| {
            target
                .version
                .as_deref()
                .map_or(*d, |v| v == r.slot || v == r.artifact.version)
        })
        .ok_or_else(|| IiError::LanguageNotInstalled(name.into()))?;
    if record.target.provider == super::OfficialProvider::Native {
        let executable = args
            .first()
            .map_or_else(|| record.binaries[0].as_str(), String::as_str);
        let allowed = [
            "gcc",
            "g++",
            "clang",
            "clang++",
            "ld",
            "as",
            "make",
            "cmake",
            "ninja",
            "pkg-config",
            "pkgconf",
            "gdb",
            "lldb",
        ];
        let (executable, forwarded) = if allowed.contains(&executable) && !args.is_empty() {
            (executable, &args[1..])
        } else {
            (record.binaries[0].as_str(), args)
        };
        let binary = which::which(executable)
            .map_err(|_| IiError::LanguageExecutableMissing(executable.into(), name.into()))?;
        if config.dry_run() {
            crate::cli::output::info(format!("Would run {} {:?}", binary.display(), forwarded));
            return Ok(());
        }
        use crate::traits::{CommandExecutor, RealCommandExecutor};
        let args = forwarded.iter().map(String::as_str).collect::<Vec<_>>();
        let command = binary
            .to_str()
            .ok_or_else(|| fail("invalid executable path"))?;
        let result = RealCommandExecutor.execute(command, &args).await;
        audit_tool(history, record, executable, forwarded, result.is_ok())?;
        return result;
    }
    let adapter = archives::resolve(&record.target)?;
    let slot = base(config, &target.ecosystem).join(&record.slot);
    let mut forwarded = args.to_vec();
    let allowed: &[&str] = match target.ecosystem.as_str() {
        "go" => &["go", "gofmt"],
        "node" => &["node", "npm", "npx", "pnpm"],
        "rust" => &["rustc", "cargo", "rustup", "rustfmt", "clippy-driver"],
        "java" => &["java", "javac", "jshell", "jar"],
        "dotnet" => &["dotnet"],
        "ruby" => &["ruby", "gem", "bundle", "bundler", "irb"],
        "php" => &["php"],
        "perl" => &["perl", "cpan", "perldoc"],
        "kotlin" => &["kotlinc", "kotlin"],
        "scala" => &["scala", "scalac"],
        "python" => &["python3", "python"],
        _ => &[],
    };
    let python_module = if target.ecosystem == "python"
        && forwarded
            .first()
            .is_some_and(|s| matches!(s.as_str(), "pip" | "venv"))
    {
        Some(forwarded.remove(0))
    } else {
        None
    };
    if let Some(module) = python_module {
        forwarded.splice(0..0, ["-m".into(), module]);
    }
    let executable = if forwarded
        .first()
        .is_some_and(|s| allowed.contains(&s.as_str()))
    {
        forwarded.remove(0)
    } else {
        adapter.executable().to_string()
    };
    let binary = slot.join("bin").join(&executable);
    if !binary.is_file() {
        return Err(IiError::LanguageExecutableMissing(executable, name.into()));
    }
    if config.dry_run() {
        crate::cli::output::info(format!("Would run {} {:?}", binary.display(), forwarded));
        return Ok(());
    }
    let command = binary
        .to_str()
        .ok_or_else(|| fail("invalid executable path"))?;
    let mut paths = vec![slot.join("bin")];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let path = std::env::join_paths(paths).map_err(|e| fail(e.to_string()))?;
    let mut env_args = vec![format!("PATH={}", path.to_string_lossy())];
    if target.ecosystem == "java" {
        env_args.push(format!("JAVA_HOME={}", slot.display()));
    }
    if target.ecosystem == "dotnet" {
        env_args.push(format!("DOTNET_ROOT={}", slot.display()));
    }
    if target.ecosystem == "rust" {
        env_args.push(format!("RUSTUP_HOME={}", slot.join("rustup").display()));
        env_args.push(format!("CARGO_HOME={}", slot.join("cargo").display()));
        env_args.push(format!("RUSTUP_TOOLCHAIN={}", record.artifact.version));
    }
    env_args.push(command.to_string());
    env_args.extend(forwarded.iter().cloned());
    let args = env_args.iter().map(String::as_str).collect::<Vec<_>>();
    use crate::traits::CommandExecutor;
    let result = crate::traits::RealCommandExecutor
        .execute("env", &args)
        .await;
    audit_tool(history, record, &executable, &forwarded, result.is_ok())?;
    result
}

fn audit_tool(
    history: &History,
    record: &LanguageRecord,
    executable: &str,
    arguments: &[String],
    success: bool,
) -> Result<()> {
    history.record_with_meta(
        Action::Unknown("tool".into()),
        &record.target.ecosystem,
        success,
        OperationMetaBuilder::new(PackageSource::Language)
            .slot(&record.slot)
            .version(&record.artifact.version)
            .details(OperationDetails::LanguageTool {
                executable: executable.into(),
                arguments: arguments.to_vec(),
            })
            .build(),
    )?;
    Ok(())
}

pub async fn replay(
    config: &Config,
    history: &History,
    operation: &crate::core::history::Operation,
    redo: bool,
) -> Result<()> {
    if let Some(OperationDetails::Language(record)) = &operation.details {
        if record.target.provider == super::OfficialProvider::Native {
            let install = (operation.action == Action::Install && redo)
                || (operation.action == Action::Remove && !redo);
            let prompt = crate::cli::prompts::PromptBehavior::new(true, false);
            return if install {
                super::native::install(config, history, record.target.clone(), prompt, false).await
            } else {
                let live = store::list(&history.db, Some(&record.target.ecosystem))?
                    .into_iter()
                    .find(|(r, _)| r.slot == record.slot)
                    .ok_or_else(|| IiError::PackageNotInstalled(record.slot.clone()))?
                    .0;
                super::native::remove(config, history, &live, prompt, false).await
            };
        }
    }
    if let Some(OperationDetails::LanguageComponent { before, after }) = &operation.details {
        let desired = if redo { after } else { before };
        let records = store::list(&history.db, Some("node"))?;
        let (live, _) = records
            .iter()
            .find(|(r, _)| r.slot == desired.slot)
            .ok_or_else(|| IiError::PackageNotInstalled(desired.slot.clone()))?;
        return match desired.pnpm_version.as_deref() {
            Some(version) => set_pnpm(config, history, live, Some(version), false).await,
            None => remove_pnpm(config, history, live, false),
        };
    }
    if let Some(OperationDetails::LanguageSwitch { before, after }) = &operation.details {
        let record = if redo { after } else { before };
        return select_internal(
            config,
            history,
            &record.target.ecosystem,
            &record.slot,
            false,
        );
    }
    let Some(OperationDetails::Language(record)) = &operation.details else {
        return Err(fail("missing language history metadata"));
    };
    let install = (operation.action == Action::Install && redo)
        || (operation.action == Action::Remove && !redo);
    if install {
        install_artifact(
            config,
            history,
            record.target.clone(),
            record.artifact.clone(),
            false,
        )
        .await
    } else {
        let mut target = record.target.clone();
        target.version = Some(record.slot.clone());
        remove(config, history, target, false)
    }
}

pub async fn update(
    config: &Config,
    history: &History,
    name: &str,
    prompt: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    let target = parse(name)?;
    if target.component == super::LanguageComponent::PackageManager {
        return Err(IiError::UnsupportedOperation(
            "package-manager updates are not implemented yet".into(),
        ));
    }
    let records = store::list(&history.db, Some(&target.ecosystem))?;
    let (old, was_default) = records
        .iter()
        .find(|(r, d)| {
            target
                .version
                .as_deref()
                .map_or(*d, |v| v == r.slot || v == r.artifact.version)
        })
        .ok_or_else(|| IiError::LanguageNotInstalled(name.into()))?;
    crate::cli::output::info(format!(
        "Selected {} slot {} ({}{})",
        target.ecosystem,
        old.slot,
        old.artifact.version,
        if *was_default { ", default" } else { "" }
    ));
    let mut next = old.target.clone();
    next.version = None;
    next.version = if next.provider == super::OfficialProvider::Rustup {
        Some(next.channel.clone().unwrap_or_else(|| "stable".into()))
    } else {
        None
    };
    next.toolchain = None;
    next.slot = None;
    check_scope(config, &next)?;
    if next.provider == super::OfficialProvider::Native {
        return Err(IiError::UnsupportedOperation("update system toolchains using the distribution package manager; version rollback cannot be guaranteed".into()));
    }
    confirm_source_build(config, &next, prompt)?;
    let spec = catalog::find(&next.ecosystem).ok_or_else(|| fail("unknown language"))?;
    crate::cli::output::info(format!("Checking latest version of {name}..."));
    let artifact = archives::resolve(&next)?
        .resolve_version(&next, spec)
        .await?;
    if artifact.version == old.artifact.version {
        crate::cli::output::info(format!("{} is up to date.", next.ecosystem));
        return Ok(());
    }
    if config.dry_run() {
        crate::cli::output::info(format!(
            "Would update {} to {}",
            next.ecosystem, artifact.version
        ));
        return Ok(());
    }
    let existing = records.iter().any(|(r, _)| r.slot == artifact.version);
    if !existing {
        install_artifact(config, history, next.clone(), artifact.clone(), false).await?;
    }
    if !*was_default {
        if !existing {
            let record = store::list(&history.db, Some(&next.ecosystem))?
                .into_iter()
                .find(|(record, _)| record.slot == artifact.version)
                .ok_or_else(|| fail("updated slot missing"))?
                .0;
            record_history(history, Action::Install, &record)?;
        }
        return Ok(());
    }
    if let Err(error) = select_internal(config, history, &next.ecosystem, &artifact.version, false)
    {
        if !existing {
            next.version = Some(artifact.version);
            let _ = remove(config, history, next, false);
        }
        return Err(error);
    }
    let new = store::list(&history.db, Some(&next.ecosystem))?
        .into_iter()
        .find(|(r, _)| r.slot == artifact.version)
        .ok_or_else(|| fail("updated slot missing"))?
        .0;
    history.record_with_meta(
        Action::Update,
        &next.ecosystem,
        true,
        OperationMetaBuilder::new(PackageSource::Language)
            .slot(&new.slot)
            .version(&new.artifact.version)
            .details(OperationDetails::LanguageSwitch {
                before: old.clone(),
                after: new,
            })
            .build(),
    )?;
    Ok(())
}

/// Install the official pnpm package with the selected Node.js npm, into an isolated prefix.
async fn install_pnpm(slot: &Path, scratch: &Path, requested: &str) -> Result<String> {
    use crate::traits::{CommandExecutor, RealCommandExecutor};
    use std::os::unix::fs::symlink;
    let npm = slot.join("bin/npm");
    let npm = npm.to_str().ok_or_else(|| fail("invalid npm path"))?;
    let mut paths = vec![slot.join("bin")];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let path = std::env::join_paths(paths).map_err(|e| fail(e.to_string()))?;
    let path = format!("PATH={}", path.to_string_lossy());
    let user_config = scratch.join("npm-user.conf");
    let global_config = scratch.join("npm-global.conf");
    fs::write(&user_config, "")?;
    fs::write(&global_config, "")?;
    let user_config = user_config
        .to_str()
        .ok_or_else(|| fail("invalid npm config path"))?;
    let global_config = global_config
        .to_str()
        .ok_or_else(|| fail("invalid npm config path"))?;
    let executor = RealCommandExecutor;
    let version = if requested == "latest" {
        executor
            .execute_capture(
                "env",
                &[
                    &path,
                    npm,
                    "--userconfig",
                    user_config,
                    "--globalconfig",
                    global_config,
                    "--registry=https://registry.npmjs.org/",
                    "view",
                    "pnpm",
                    "version",
                ],
            )
            .await?
            .trim()
            .to_string()
    } else {
        requested.to_string()
    };
    super::target::validate_version(&version).map_err(fail)?;
    if !version
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-' || b.is_ascii_alphabetic())
    {
        return Err(fail("invalid pnpm version"));
    }
    let prefix = slot.join(".ii/pnpm");
    fs::create_dir_all(prefix.parent().unwrap())?;
    let prefix_str = prefix.to_str().ok_or_else(|| fail("invalid pnpm prefix"))?;
    let cache = scratch.join("npm-cache");
    let cache = cache.to_str().ok_or_else(|| fail("invalid npm cache"))?;
    let package = format!("pnpm@{version}");
    executor
        .execute(
            "env",
            &[
                &path,
                npm,
                "--userconfig",
                user_config,
                "--globalconfig",
                global_config,
                "--registry=https://registry.npmjs.org/",
                "--ignore-scripts",
                "--engine-strict",
                "--no-audit",
                "--no-fund",
                "--cache",
                cache,
                "install",
                "--global",
                "--prefix",
                prefix_str,
                &package,
            ],
        )
        .await?;
    let executable = prefix.join("bin/pnpm");
    if !executable.is_file()
        || !executable
            .canonicalize()?
            .starts_with(prefix.canonicalize()?)
    {
        return Err(fail("npm did not create an isolated pnpm executable"));
    }
    symlink("../.ii/pnpm/bin/pnpm", slot.join("bin/pnpm"))?;
    Ok(version)
}

async fn set_pnpm(
    config: &Config,
    history: &History,
    record: &LanguageRecord,
    version: Option<&str>,
    log: bool,
) -> Result<()> {
    check_scope(config, &record.target)?;
    if config.dry_run() {
        crate::cli::output::info(format!("Would install pnpm for node@{}", record.slot));
        return Ok(());
    }
    if record.pnpm_version.is_some() {
        return Err(fail("pnpm is already installed for this slot"));
    }
    let root = base(config, "node");
    let slot = root.join(&record.slot);
    if slots::inventory(&slot)? != record.inventory {
        return Err(fail("runtime has untracked or modified files"));
    }
    let temp = tempfile::tempdir_in(&root)?;
    // Build the child in a staging directory using the selected runtime.
    let staged = temp.path().join("stage");
    fs::create_dir_all(staged.join("bin"))?;
    for name in ["node", "npm"] {
        std::os::unix::fs::symlink(slot.join("bin").join(name), staged.join("bin").join(name))?;
    }
    let resolved = install_pnpm(&staged, temp.path(), version.unwrap_or("latest")).await?;
    let child = slot.join(".ii");
    if fs::symlink_metadata(&child).is_ok() || fs::symlink_metadata(slot.join("bin/pnpm")).is_ok() {
        return Err(fail("pnpm component path already exists"));
    }
    fs::rename(staged.join(".ii"), &child)?;
    let link = slot.join("bin/pnpm");
    if let Err(e) = std::os::unix::fs::symlink("../.ii/pnpm/bin/pnpm", &link) {
        let _ = fs::rename(&child, temp.path().join("rollback"));
        return Err(e.into());
    }
    let mut after = record.clone();
    after.pnpm_version = Some(resolved);
    after.binaries.push("pnpm".into());
    after.binaries.sort();
    after.inventory = slots::inventory(&slot)?;
    let is_default = store::list(&history.db, Some("node"))?
        .iter()
        .any(|(r, d)| *d && r.slot == record.slot);
    let result = (|| {
        let tx = history.db.unchecked_transaction()?;
        store::save(&history.db, &after, &slot, is_default)?;
        if is_default {
            switch(
                &root,
                Some(&record.slot),
                Some(&record.slot),
                &after.binaries,
            )?;
        }
        if log {
            record_component_history(history, Action::Install, record, &after)?;
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(link);
        let _ = fs::rename(child, temp.path().join("rollback"));
        if is_default {
            let _ = fs::remove_file(root.join("bin/pnpm"));
        }
        return Err(error);
    }
    crate::cli::output::success(format!("Installed pnpm for node@{}", record.slot));
    Ok(())
}

fn record_component_history(
    history: &History,
    action: Action,
    before: &LanguageRecord,
    after: &LanguageRecord,
) -> Result<()> {
    history.record_with_meta(
        action,
        "node",
        true,
        OperationMetaBuilder::new(PackageSource::Language)
            .slot(&after.slot)
            .version(&after.artifact.version)
            .details(OperationDetails::LanguageComponent {
                before: before.clone(),
                after: after.clone(),
            })
            .build(),
    )?;
    Ok(())
}

fn remove_pnpm(
    config: &Config,
    history: &History,
    record: &LanguageRecord,
    log: bool,
) -> Result<()> {
    check_scope(config, &record.target)?;
    if record.pnpm_version.is_none() {
        return Err(fail("pnpm is not installed"));
    }
    let root = base(config, "node");
    let slot = root.join(&record.slot);
    if slots::inventory(&slot)? != record.inventory {
        return Err(fail("runtime has untracked or modified files"));
    }
    if config.dry_run() {
        crate::cli::output::info(format!("Would remove pnpm from node@{}", record.slot));
        return Ok(());
    }
    let is_default = store::list(&history.db, Some("node"))?
        .iter()
        .any(|(r, d)| *d && r.slot == record.slot);
    let launcher = root.join("bin/pnpm");
    if is_default && fs::read_link(&launcher)? != Path::new("../current/bin/pnpm") {
        return Err(fail("pnpm launcher was changed outside ii"));
    }
    let temp = tempfile::tempdir_in(&root)?;
    let saved = temp.path().join("component");
    let child = slot.join(".ii");
    let link = slot.join("bin/pnpm");
    fs::rename(&child, &saved)?;
    if let Err(e) = fs::rename(&link, temp.path().join("link")) {
        let _ = fs::rename(&saved, &child);
        return Err(e.into());
    }
    let mut after = record.clone();
    after.pnpm_version = None;
    after.target.package_manager = Some(super::PackageManagerId::Npm);
    after.target.component = super::LanguageComponent::Runtime;
    after.binaries.retain(|b| b != "pnpm");
    after.inventory = slots::inventory(&slot)?;
    let result = (|| {
        let tx = history.db.unchecked_transaction()?;
        store::save(&history.db, &after, &slot, is_default)?;
        if is_default {
            fs::remove_file(&launcher)?;
        }
        if log {
            record_component_history(history, Action::Remove, record, &after)?;
        }
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::rename(saved, child);
        let _ = fs::rename(temp.path().join("link"), link);
        if is_default && fs::symlink_metadata(&launcher).is_err() {
            let _ = slots::replace_link(&launcher, Path::new("../current/bin/pnpm"));
        }
        return Err(error);
    }
    crate::cli::output::success(format!("Removed pnpm from node@{}", record.slot));
    Ok(())
}

/// Remove a selected runtime, delegating system toolchains to the distribution.
pub async fn remove_target(
    config: &Config,
    history: &History,
    target: LanguageTarget,
    prompt: crate::cli::prompts::PromptBehavior,
    log: bool,
) -> Result<()> {
    if target.provider == super::OfficialProvider::Native {
        let records = store::list(&history.db, Some(&target.ecosystem))?;
        let (record, _) = records
            .iter()
            .find(|(r, d)| target.version.as_deref().map_or(*d, |v| v == r.slot))
            .ok_or_else(|| IiError::LanguageNotInstalled(target.ecosystem.clone()))?;
        return super::native::remove(config, history, record, prompt, log).await;
    }
    remove(config, history, target, log)
}

pub fn shell_variables(config: &Config, history: &History) -> Result<Vec<(String, String)>> {
    let mut vars = Vec::new();
    for (scope, record) in shell_defaults(config, history)? {
        vars.extend(environment::variables(&scope, &record.target.ecosystem));
    }
    vars.sort();
    vars.dedup();
    Ok(vars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    fn fixture() -> (TempDir, Config, History, Artifact) {
        let temp = TempDir::new().unwrap();
        let mut config = Config::new().unwrap();
        config.root_dir = temp.path().join("config");
        config.db_path = temp.path().join("data/ii.db");
        fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();
        let history = History::new(&config.db_path).unwrap();
        let archive = temp.path().join("go.tar.gz");
        let file = fs::File::create(&archive).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        let mut tar = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(4);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, "go/bin/go", &b"test"[..])
            .unwrap();
        let mut encoder = tar.into_inner().unwrap();
        encoder.flush().unwrap();
        encoder.finish().unwrap();
        let sha256 = crate::app::tar::verifier::TarVerifier::new()
            .compute_sha256(&archive)
            .unwrap();
        let artifact = Artifact {
            version: "1.24.5".into(),
            url: "https://go.dev/dl/go1.24.5.linux-amd64.tar.gz".into(),
            sha256,
            sha512: None,
            archive_name: "go.tar.gz".into(),
        };
        (temp, config, history, artifact)
    }

    #[tokio::test]
    async fn tool_reports_missing_language() {
        let (_temp, config, history, _artifact) = fixture();
        for selector in ["go", "go@1.24.5"] {
            let error = execute(&config, &history, selector, &["--version".into()])
                .await
                .unwrap_err();
            assert!(matches!(&error, IiError::LanguageNotInstalled(name) if name == selector));
            assert_eq!(error.exit_code(), 3);
        }
    }

    #[tokio::test]
    async fn staged_install_remove_and_history_are_isolated() {
        let (temp, config, history, artifact) = fixture();
        let target = parse("go@1.24.5").unwrap();
        install_with_archive(
            &config,
            &history,
            target.clone(),
            artifact,
            true,
            Some(&temp.path().join("go.tar.gz")),
        )
        .await
        .unwrap();
        let root = base(&config, "go");
        assert!(root.join("bin/go").is_file());
        assert_eq!(store::list(&history.db, Some("go")).unwrap().len(), 1);
        let operation = history.get_package_history("go").unwrap().pop().unwrap();
        assert_eq!(operation.source, PackageSource::Language);
        replay(&config, &history, &operation, false).await.unwrap();
        assert!(store::list(&history.db, Some("go")).unwrap().is_empty());
        assert!(!root.join("1.24.5").exists());
    }

    #[tokio::test]
    async fn checksum_failure_and_untracked_changes_are_safe() {
        let (temp, config, history, mut artifact) = fixture();
        let target = parse("go").unwrap();
        artifact.sha256 = "0".repeat(64);
        assert!(install_with_archive(
            &config,
            &history,
            target.clone(),
            artifact.clone(),
            true,
            Some(&temp.path().join("go.tar.gz"))
        )
        .await
        .is_err());
        assert!(store::list(&history.db, Some("go")).unwrap().is_empty());
        assert!(history.get_package_history("go").unwrap().is_empty());
        artifact.sha256 = crate::app::tar::verifier::TarVerifier::new()
            .compute_sha256(&temp.path().join("go.tar.gz"))
            .unwrap();
        install_with_archive(
            &config,
            &history,
            target.clone(),
            artifact,
            true,
            Some(&temp.path().join("go.tar.gz")),
        )
        .await
        .unwrap();
        fs::write(base(&config, "go").join("1.24.5/untracked"), b"keep").unwrap();
        assert!(remove(&config, &history, target, true).is_err());
        assert!(base(&config, "go").join("1.24.5/untracked").exists());
    }
}
