//! Distribution-owned C and C++ toolchains. Only explicitly requested system scope may mutate them.
use super::{
    adapter::Artifact,
    store::{self, LanguageRecord},
    LanguageTarget,
};
use crate::backends::native::{detect::Distro, PackageManagerExecutor};
use crate::cli::prompts::PromptBehavior;
use crate::config::{Config, ConfigMode};
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History};
use crate::traits::{CommandExecutor, RealCommandExecutor};

pub fn baseline(distro: Distro, compiler: &str) -> Result<Vec<String>> {
    if !matches!(compiler, "gcc" | "clang") {
        return Err(IiError::InvalidOperation(
            "C/C++ toolchain must be gcc or clang".into(),
        ));
    }
    let packages: &[&str] = match (distro, compiler) {
        (Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop, "gcc") => &[
            "gcc",
            "g++",
            "libc6-dev",
            "binutils",
            "make",
            "cmake",
            "ninja-build",
            "pkg-config",
            "gdb",
        ],
        (Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop, _) => &[
            "clang",
            "libc6-dev",
            "binutils",
            "make",
            "cmake",
            "ninja-build",
            "pkg-config",
            "lldb",
        ],
        (Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma, "gcc") => {
            &[
                "gcc",
                "gcc-c++",
                "glibc-devel",
                "binutils",
                "make",
                "cmake",
                "ninja-build",
                "pkgconf-pkg-config",
                "gdb",
            ]
        }
        (Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma, _) => &[
            "clang",
            "glibc-devel",
            "binutils",
            "make",
            "cmake",
            "ninja-build",
            "pkgconf-pkg-config",
            "lldb",
        ],
        (Distro::Arch | Distro::Manjaro | Distro::EndeavourOS, "gcc") => &[
            "gcc", "glibc", "binutils", "make", "cmake", "ninja", "pkgconf", "gdb",
        ],
        (Distro::Arch | Distro::Manjaro | Distro::EndeavourOS, _) => &[
            "clang", "glibc", "binutils", "make", "cmake", "ninja", "pkgconf", "lldb",
        ],
        (Distro::OpenSUSE | Distro::SUSE | Distro::SLED | Distro::SLES, "gcc") => &[
            "gcc",
            "gcc-c++",
            "glibc-devel",
            "binutils",
            "make",
            "cmake",
            "ninja",
            "pkg-config",
            "gdb",
        ],
        (Distro::OpenSUSE | Distro::SUSE | Distro::SLED | Distro::SLES, _) => &[
            "clang",
            "glibc-devel",
            "binutils",
            "make",
            "cmake",
            "ninja",
            "pkg-config",
            "lldb",
        ],
        (Distro::Alpine, "gcc") => &[
            "gcc", "g++", "musl-dev", "binutils", "make", "cmake", "samurai", "pkgconf", "gdb",
        ],
        (Distro::Alpine, _) => &[
            "clang", "musl-dev", "binutils", "make", "cmake", "samurai", "pkgconf", "lldb",
        ],
    };
    Ok(packages.iter().map(|s| (*s).into()).collect())
}

fn scope(config: &Config) -> Result<()> {
    if config.mode != ConfigMode::System || !crate::security::Security::is_root() {
        return Err(IiError::PrivilegeError(
            "C/C++ toolchains require --system and root privileges".into(),
        ));
    }
    Ok(())
}

async fn installed(distro: Distro, package: &str) -> Result<bool> {
    let (cmd, args): (&str, Vec<&str>) = match distro {
        Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop => {
            ("dpkg-query", vec!["-W", "-f=${Status}", package])
        }
        Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => ("pacman", vec!["-Q", package]),
        Distro::Alpine => ("apk", vec!["info", "-e", package]),
        _ => ("rpm", vec!["-q", "--quiet", package]),
    };
    which::which(cmd).map_err(|_| IiError::PackageManagerNotFound(cmd.into()))?;
    match RealCommandExecutor.execute_capture(cmd, &args).await {
        Ok(output) if cmd == "dpkg-query" => Ok(output.trim() == "install ok installed"),
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

pub async fn install(
    config: &Config,
    history: &History,
    mut target: LanguageTarget,
    prompt: PromptBehavior,
    log: bool,
) -> Result<()> {
    scope(config)?;
    if target.version.is_some() {
        return Err(IiError::InvalidOperation(
            "system compiler versions are selected by the distribution".into(),
        ));
    }
    let compiler = target.toolchain.as_deref().unwrap_or("gcc").to_string();
    let distro = Distro::detect()?;
    let packages = baseline(distro.clone(), &compiler)?;
    if store::exists(&history.db, &target.ecosystem, &compiler)? {
        return Err(IiError::LanguageAlreadyInstalled(format!(
            "{}@{compiler}",
            target.ecosystem
        )));
    }
    if config.dry_run() {
        crate::cli::output::info(format!(
            "Would install system packages: {}",
            packages.join(" ")
        ));
        return Ok(());
    }
    let mut owned = Vec::new();
    for package in &packages {
        if !installed(distro.clone(), package).await? {
            owned.push(package.clone());
        }
    }
    if !owned.is_empty() {
        let pm = PackageManagerExecutor::new(config)?.with_auto_yes(prompt.pm_auto_yes()?);
        pm.install(&owned).await?;
    }
    target.toolchain = Some(compiler.clone());
    let binaries = if compiler == "gcc" {
        vec!["gcc", "g++"]
    } else {
        vec!["clang", "clang++"]
    }
    .into_iter()
    .map(str::to_string)
    .collect();
    let record = LanguageRecord {
        target,
        artifact: Artifact {
            version: "system".into(),
            url: String::new(),
            sha256: String::new(),
            sha512: None,
            archive_name: String::new(),
        },
        slot: compiler,
        inventory: Default::default(),
        binaries,
        pnpm_version: None,
        environment: vec![],
        native_owned: owned,
        native_baseline: packages,
    };
    let default = store::list(&history.db, Some(&record.target.ecosystem))?.is_empty();
    let tx = history.db.unchecked_transaction()?;
    store::save(&history.db, &record, std::path::Path::new("/usr"), default)?;
    if log {
        super::workflow::record_history(history, Action::Install, &record)?;
    }
    tx.commit()?;
    Ok(())
}

pub async fn remove(
    config: &Config,
    history: &History,
    record: &LanguageRecord,
    prompt: PromptBehavior,
    log: bool,
) -> Result<()> {
    scope(config)?;
    if config.dry_run() {
        crate::cli::output::info(format!(
            "Would remove {}@{}",
            record.target.ecosystem, record.slot
        ));
        return Ok(());
    }
    let others = store::list(&history.db, None)?
        .into_iter()
        .filter(|(r, _)| {
            r.target.provider == super::OfficialProvider::Native
                && (r.target.ecosystem != record.target.ecosystem || r.slot != record.slot)
        })
        .collect::<Vec<_>>();
    let mut remove = Vec::new();
    let mut transfers = Vec::new();
    for package in &record.native_owned {
        if let Some((other, _)) = others
            .iter()
            .find(|(r, _)| r.native_baseline.contains(package))
        {
            transfers.push((other.clone(), package.clone()));
        } else {
            remove.push(package.clone());
        }
    }
    if !remove.is_empty() {
        let pm = PackageManagerExecutor::new(config)?.with_auto_yes(prompt.pm_auto_yes()?);
        pm.remove(&remove).await?;
    }
    let tx = history.db.unchecked_transaction()?;
    for (mut other, package) in transfers {
        if !other.native_owned.contains(&package) {
            other.native_owned.push(package);
        }
        let default = others.iter().any(|(r, d)| {
            *d && r.target.ecosystem == other.target.ecosystem && r.slot == other.slot
        });
        store::save(&history.db, &other, std::path::Path::new("/usr"), default)?;
    }
    store::delete(&history.db, &record.target.ecosystem, &record.slot)?;
    if log {
        super::workflow::record_history(history, Action::Remove, record)?;
    }
    tx.commit()?;
    Ok(())
}
