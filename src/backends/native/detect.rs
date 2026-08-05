use std::fs;
use std::io::{BufRead, BufReader};

use crate::core::errors::{IiError, Result};

/// Supported Linux distributions
#[allow(clippy::upper_case_acronyms)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Distro {
    Debian,
    Ubuntu,
    LinuxMint,
    Pop,
    Fedora,
    RHEL,
    CentOS,
    Rocky,
    Alma,
    Arch,
    Manjaro,
    EndeavourOS,
    OpenSUSE,
    SUSE,
    SLED,
    SLES,
    Alpine,
}

/// How repos are managed for each distro
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoManagement {
    /// Arch: Official repos only, read-only
    ArchOfficialOnly,
    /// Debian/Ubuntu: Wrapper for apt-add-repository
    AptWrapper,
    /// Fedora/RHEL: Wrapper for dnf config-manager
    DnfWrapper,
    /// openSUSE: Wrapper for zypper
    ZypperWrapper,
    /// Cross-distro: Full management by ii
    CrossDistroManaged,
}

/// Supported package managers
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Apk,
}

impl Distro {
    /// Detect the current Linux distribution by parsing /etc/os-release
    pub fn detect() -> Result<Self> {
        let os_release = "/etc/os-release";

        if !std::path::Path::new(os_release).exists() {
            return Err(IiError::DistroDetectionFailed);
        }

        let content = fs::read_to_string(os_release).map_err(|_| IiError::DistroDetectionFailed)?;

        let mut pretty_name = None;
        let mut name = None;
        let mut id_like = None;

        for line in content.lines() {
            if line.starts_with("PRETTY_NAME=") {
                pretty_name = Some(line.trim_start_matches("PRETTY_NAME=").trim_matches('"'));
            } else if line.starts_with("NAME=") {
                name = Some(line.trim_start_matches("NAME=").trim_matches('"'));
            } else if line.starts_with("ID_LIKE=") {
                id_like = Some(line.trim_start_matches("ID_LIKE=").trim_matches('"'));
            }
        }

        // Try to identify distro from known patterns
        let distro_str = pretty_name.or(name).ok_or(IiError::DistroDetectionFailed)?;

        // Check for specific distributions
        if distro_str.contains("Ubuntu") || name == Some("Ubuntu") {
            return Ok(Distro::Ubuntu);
        }

        if distro_str.contains("Linux Mint") || name == Some("Linux Mint") {
            return Ok(Distro::LinuxMint);
        }

        if distro_str.contains("Pop!_OS") || name == Some("Pop") {
            return Ok(Distro::Pop);
        }

        if distro_str.contains("Debian") || name == Some("Debian") {
            return Ok(Distro::Debian);
        }

        if distro_str.contains("Fedora") || name == Some("Fedora") {
            return Ok(Distro::Fedora);
        }

        if distro_str.contains("Red Hat Enterprise")
            || distro_str.contains("RHEL")
            || name == Some("rhel")
        {
            return Ok(Distro::RHEL);
        }

        if distro_str.contains("CentOS") || name == Some("CentOS") {
            return Ok(Distro::CentOS);
        }

        if distro_str.contains("Rocky") || name == Some("Rocky") {
            return Ok(Distro::Rocky);
        }

        if distro_str.contains("AlmaLinux") || name == Some("AlmaLinux") {
            return Ok(Distro::Alma);
        }

        if distro_str.contains("Arch") || name == Some("Arch") {
            return Ok(Distro::Arch);
        }

        if distro_str.contains("Manjaro") || name == Some("Manjaro") {
            return Ok(Distro::Manjaro);
        }

        if distro_str.contains("EndeavourOS") || name == Some("EndeavourOS") {
            return Ok(Distro::EndeavourOS);
        }

        if distro_str.contains("openSUSE Leap") || distro_str.contains("openSUSE") {
            return Ok(Distro::OpenSUSE);
        }

        if distro_str.contains("SUSE") || name == Some("suse") {
            return Ok(Distro::SUSE);
        }

        if distro_str.contains("SLED") || name == Some("SLED") {
            return Ok(Distro::SLED);
        }

        if distro_str.contains("SLES") || name == Some("SLES") {
            return Ok(Distro::SLES);
        }

        if distro_str.contains("Alpine") || name == Some("Alpine") {
            return Ok(Distro::Alpine);
        }

        // Fall back to ID_LIKE parsing
        if let Some(id_like_str) = id_like {
            if id_like_str.contains("debian") || id_like_str.contains("ubuntu") {
                return Ok(Distro::Debian);
            }
            if id_like_str.contains("rhel") || id_like_str.contains("fedora") {
                return Ok(Distro::Fedora);
            }
            if id_like_str.contains("arch") {
                return Ok(Distro::Arch);
            }
            if id_like_str.contains("suse") {
                return Ok(Distro::OpenSUSE);
            }
        }

        Err(IiError::UnsupportedDistro(distro_str.to_string()))
    }

    /// Simple distro detection fallback - returns the ID field from /etc/os-release
    /// This is a simpler version that can be used as a fallback when the full detection fails
    pub fn detect_simple() -> String {
        let os_release = "/etc/os-release";

        if !std::path::Path::new(os_release).exists() {
            return "unknown".to_string();
        }

        let file = fs::File::open(os_release);
        if let Ok(file) = file {
            let reader = BufReader::new(file);
            for line in reader.lines().map_while(|line| line.ok()) {
                if let Some(value) = line.strip_prefix("ID=") {
                    return value.trim_matches('"').to_string();
                }
            }
        }
        "unknown".to_string()
    }

    /// Get the package manager for this distribution
    pub fn package_manager(&self) -> PackageManager {
        match self {
            Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop => {
                PackageManager::Apt
            }
            Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma => {
                PackageManager::Dnf
            }
            Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => PackageManager::Pacman,
            Distro::OpenSUSE | Distro::SUSE | Distro::SLED | Distro::SLES => PackageManager::Zypper,
            Distro::Alpine => PackageManager::Apk,
        }
    }

    /// Get the repo management strategy for this distribution
    pub fn repo_management(&self) -> RepoManagement {
        match self {
            Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => {
                RepoManagement::ArchOfficialOnly
            }
            Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop => {
                RepoManagement::AptWrapper
            }
            Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma => {
                RepoManagement::DnfWrapper
            }
            Distro::OpenSUSE | Distro::SUSE | Distro::SLED | Distro::SLES => {
                RepoManagement::ZypperWrapper
            }
            Distro::Alpine => RepoManagement::CrossDistroManaged,
        }
    }
}

/// Known Arch-family keyring package names.
///
/// When any of these appear in pending upgrades (`pacman -Qu`), they must be
/// applied alone first so the GPG trust chain is current before other packages
/// are validated (ArchWiki package signing guidance).
pub const ARCH_KEYRING_PACKAGES: &[&str] = &[
    "archlinux-keyring",
    "manjaro-keyring",
    "endeavouros-keyring",
    "cachyos-keyring",
];

fn command_with_global_yes(program: &str, action: &str, assume_yes: bool) -> Vec<String> {
    let mut command = vec![program.to_string()];
    if assume_yes {
        command.push("-y".to_string());
    }
    command.push(action.to_string());
    command
}

fn command_with_pacman_yes(action: &str, assume_yes: bool) -> Vec<String> {
    let mut command = vec!["pacman".to_string(), action.to_string()];
    if assume_yes {
        command.push("--noconfirm".to_string());
    }
    command
}

impl PackageManager {
    /// Whether `name` is a known Arch-family keyring package.
    pub fn is_arch_keyring_package(name: &str) -> bool {
        ARCH_KEYRING_PACKAGES.contains(&name)
    }

    /// Filter a list of package names to only known Arch-family keyrings.
    pub fn filter_keyring_packages(packages: &[String]) -> Vec<String> {
        packages
            .iter()
            .filter(|p| Self::is_arch_keyring_package(p))
            .cloned()
            .collect()
    }

    /// Parse package names from `pacman -Qu` output.
    ///
    /// Lines look like: `archlinux-keyring 20240101-1 -> 20240201-1`
    pub fn parse_pacman_upgrade_names(output: &str) -> Vec<String> {
        output
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty() {
                    return None;
                }
                line.split_whitespace().next().map(|s| s.to_string())
            })
            .collect()
    }

    /// Command to list packages with pending upgrades (`pacman -Qu`).
    pub fn list_upgrades_command(&self) -> Option<Vec<String>> {
        match self {
            PackageManager::Pacman => Some(vec!["pacman".to_string(), "-Qu".to_string()]),
            _ => None,
        }
    }

    /// Read-only command that lists packages with available updates.
    pub fn available_updates_command(&self) -> Vec<String> {
        match self {
            PackageManager::Apt => vec!["apt".into(), "list".into(), "--upgradable".into()],
            PackageManager::Dnf => vec![
                "dnf".into(),
                "repoquery".into(),
                "--upgrades".into(),
                "--qf".into(),
                "%{name}".into(),
            ],
            PackageManager::Pacman => vec!["pacman".into(), "-Qu".into()],
            PackageManager::Zypper => {
                vec![
                    "zypper".into(),
                    "--non-interactive".into(),
                    "list-updates".into(),
                ]
            }
            PackageManager::Apk => {
                vec!["apk".into(), "version".into(), "-l".into(), "<".into()]
            }
        }
    }

    /// Parse package names from the manager's read-only update listing.
    pub fn parse_available_update_names(&self, output: &str) -> Vec<String> {
        output
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty()
                    || line.starts_with("Listing")
                    || line.starts_with("Loading")
                    || line.starts_with("Repository")
                    || line.starts_with("S |")
                    || line.starts_with("--")
                {
                    return None;
                }
                let name = match self {
                    PackageManager::Apt => line.split('/').next(),
                    PackageManager::Zypper => line.split('|').nth(2).map(str::trim),
                    _ => line.split_whitespace().next(),
                }?;
                (!name.is_empty()).then(|| name.to_string())
            })
            .collect()
    }

    /// Command to sync package databases only (`pacman -Sy`).
    ///
    /// Used before querying pending upgrades so `-Qu` reflects remote state.
    pub fn sync_databases_command(&self) -> Option<Vec<String>> {
        match self {
            PackageManager::Pacman => Some(vec!["pacman".to_string(), "-Sy".to_string()]),
            _ => None,
        }
    }

    /// Install/upgrade only the given keyring packages (DB already synced).
    ///
    /// Uses `pacman -S --needed` so already-current keyrings are skipped.
    pub fn keyring_only_install_command(
        &self,
        keyrings: &[&str],
        assume_yes: bool,
    ) -> Option<Vec<String>> {
        if !matches!(self, PackageManager::Pacman) || keyrings.is_empty() {
            return None;
        }
        let mut cmd = vec![
            "pacman".to_string(),
            "-S".to_string(),
            "--needed".to_string(),
        ];
        if assume_yes {
            cmd.push("--noconfirm".to_string());
        }
        cmd.extend(keyrings.iter().map(|s| (*s).to_string()));
        Some(cmd)
    }

    /// Generate the command to install packages.
    ///
    /// When `assume_yes` is true (ii `-y` / `--yes` / `--no-confirm`), inserts the
    /// package manager's non-interactive flag. For dnf/apt/zypper the flag is a
    /// **global** option (`dnf -y install …`) so dnf5 and friends always accept it.
    pub fn install_command(&self, packages: &[&str], assume_yes: bool) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                // Global -y: apt-get -y install …
                let mut cmd = vec!["apt-get".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("install".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Dnf => {
                // Global -y is required for reliable dnf5 non-interactive use:
                // `dnf -y remove …` (not only `dnf remove -y …`).
                let mut cmd = vec!["dnf".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("install".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Pacman => {
                let mut cmd = vec!["pacman".to_string(), "-S".to_string()];
                if assume_yes {
                    cmd.push("--noconfirm".to_string());
                }
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Zypper => {
                let mut cmd = vec!["zypper".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("install".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Apk => {
                let mut cmd = vec!["apk".to_string(), "add".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
        }
    }

    /// Generate the command to remove packages.
    ///
    /// When `assume_yes` is true, inserts non-interactive flags (same placement as install).
    pub fn remove_command(&self, packages: &[&str], assume_yes: bool) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                let mut cmd = vec!["apt-get".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("remove".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Dnf => {
                let mut cmd = vec!["dnf".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("remove".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Pacman => {
                let mut cmd = vec!["pacman".to_string(), "-R".to_string()];
                if assume_yes {
                    cmd.push("--noconfirm".to_string());
                }
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Zypper => {
                let mut cmd = vec!["zypper".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("remove".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Apk => {
                let mut cmd = vec!["apk".to_string(), "del".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
        }
    }

    /// Check if update command already performs upgrade (e.g., pacman -Syu, dnf update)
    pub fn update_includes_upgrade(&self) -> bool {
        matches!(self, PackageManager::Pacman | PackageManager::Dnf)
    }

    /// Generate the command to update all packages.
    pub fn update_command(&self, assume_yes: bool) -> Vec<String> {
        match self {
            PackageManager::Apt => command_with_global_yes("apt-get", "update", assume_yes),
            PackageManager::Dnf => command_with_global_yes("dnf", "update", assume_yes),
            PackageManager::Pacman => command_with_pacman_yes("-Syu", assume_yes),
            PackageManager::Zypper => command_with_global_yes("zypper", "update", assume_yes),
            PackageManager::Apk => vec!["apk".to_string(), "update".to_string()],
        }
    }

    /// Whether this package manager safely supports updating one package.
    pub fn supports_targeted_update(&self) -> bool {
        !matches!(self, PackageManager::Pacman)
    }

    /// Stable command name used in history and diagnostics.
    pub fn name(&self) -> &'static str {
        match self {
            PackageManager::Apt => "apt",
            PackageManager::Dnf => "dnf",
            PackageManager::Pacman => "pacman",
            PackageManager::Zypper => "zypper",
            PackageManager::Apk => "apk",
        }
    }

    /// Build a version-specific install command when the manager can safely
    /// request a repository-provided older version without a local artifact.
    pub fn install_version_command(
        &self,
        package: &str,
        version: &str,
        assume_yes: bool,
        downgrade: bool,
    ) -> Option<Vec<String>> {
        match self {
            PackageManager::Apt => {
                let mut command = command_with_global_yes("apt-get", "install", assume_yes);
                if downgrade {
                    command.push("--allow-downgrades".to_string());
                }
                command.push(format!("{package}={version}"));
                Some(command)
            }
            PackageManager::Dnf => {
                let action = if downgrade { "downgrade" } else { "install" };
                let mut command = command_with_global_yes("dnf", action, assume_yes);
                command.push(format!("{package}-{version}"));
                Some(command)
            }
            PackageManager::Zypper => {
                let mut command = command_with_global_yes("zypper", "install", assume_yes);
                if downgrade {
                    command.push("--oldpackage".to_string());
                }
                command.push(format!("{package}={version}"));
                Some(command)
            }
            PackageManager::Apk => {
                let mut command = vec!["apk".to_string(), "add".to_string()];
                if downgrade {
                    command.push("--force-downgrade".to_string());
                }
                command.push(format!("{package}={version}"));
                Some(command)
            }
            PackageManager::Pacman => None,
        }
    }

    /// Generate a command that updates exactly one package.
    pub fn update_package_command(&self, name: &str, assume_yes: bool) -> Option<Vec<String>> {
        if !self.supports_targeted_update() {
            return None;
        }
        let mut command = match self {
            PackageManager::Apt => command_with_global_yes("apt-get", "install", assume_yes),
            PackageManager::Dnf => command_with_global_yes("dnf", "upgrade", assume_yes),
            PackageManager::Zypper => command_with_global_yes("zypper", "update", assume_yes),
            PackageManager::Apk => vec!["apk".to_string(), "upgrade".to_string()],
            PackageManager::Pacman => unreachable!(),
        };
        command.push(name.to_string());
        Some(command)
    }

    /// Generate the command to refresh package cache
    pub fn refresh_command(&self) -> Vec<String> {
        match self {
            PackageManager::Apt => vec!["apt-get".to_string(), "update".to_string()],
            PackageManager::Dnf => vec!["dnf".to_string(), "makecache".to_string()],
            PackageManager::Pacman => vec!["pacman".to_string(), "-Syy".to_string()],
            PackageManager::Zypper => vec!["zypper".to_string(), "refresh".to_string()],
            PackageManager::Apk => vec!["apk".to_string(), "update".to_string()],
        }
    }

    /// Generate the command to upgrade all packages.
    pub fn upgrade_command(&self, assume_yes: bool) -> Vec<String> {
        match self {
            PackageManager::Apt => command_with_global_yes("apt-get", "upgrade", assume_yes),
            PackageManager::Dnf => command_with_global_yes("dnf", "upgrade", assume_yes),
            PackageManager::Pacman => command_with_pacman_yes("-Su", assume_yes),
            PackageManager::Zypper => command_with_global_yes("zypper", "update", assume_yes),
            PackageManager::Apk => vec!["apk".to_string(), "upgrade".to_string()],
        }
    }

    /// Check if a package is installed
    pub fn check_installed_command(&self, package: &str) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                vec!["dpkg".to_string(), "-s".to_string(), package.to_string()]
            }
            PackageManager::Dnf => {
                vec!["rpm".to_string(), "-q".to_string(), package.to_string()]
            }
            PackageManager::Pacman => {
                vec!["pacman".to_string(), "-Q".to_string(), package.to_string()]
            }
            PackageManager::Zypper => {
                vec!["rpm".to_string(), "-q".to_string(), package.to_string()]
            }
            PackageManager::Apk => {
                vec![
                    "apk".to_string(),
                    "info".to_string(),
                    "-e".to_string(),
                    package.to_string(),
                ]
            }
        }
    }

    /// Generate the command to purge packages (remove including configuration files).
    pub fn purge_command(&self, packages: &[&str], assume_yes: bool) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                let mut cmd = vec!["apt-get".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("purge".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Dnf => {
                let mut cmd = vec!["dnf".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("remove".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Pacman => {
                let mut cmd = vec!["pacman".to_string(), "-Rns".to_string()];
                if assume_yes {
                    cmd.push("--noconfirm".to_string());
                }
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Zypper => {
                let mut cmd = vec!["zypper".to_string()];
                if assume_yes {
                    cmd.push("-y".to_string());
                }
                cmd.push("remove".to_string());
                cmd.push("--clean-deps".to_string());
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Apk => {
                let mut cmd = vec!["apk".to_string(), "del".to_string(), "--purge".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
        }
    }

    /// Generate the command to list all installed packages
    pub fn list_command(&self) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                vec![
                    "dpkg-query".to_string(),
                    "-W".to_string(),
                    "-f=${Package}\t${Version}\t${Architecture}\n".to_string(),
                ]
            }
            PackageManager::Dnf => {
                vec![
                    "rpm".to_string(),
                    "-qa".to_string(),
                    "--queryformat".to_string(),
                    "%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\n".to_string(),
                ]
            }
            PackageManager::Pacman => {
                vec!["pacman".to_string(), "-Q".to_string()]
            }
            PackageManager::Zypper => {
                vec![
                    "rpm".to_string(),
                    "-qa".to_string(),
                    "--queryformat".to_string(),
                    "%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\n".to_string(),
                ]
            }
            PackageManager::Apk => {
                vec!["apk".to_string(), "info".to_string(), "-vv".to_string()]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_manager_commands() {
        let apt = PackageManager::Apt;
        assert_eq!(
            apt.install_command(&["vim", "curl"], false),
            vec!["apt-get", "install", "vim", "curl"]
        );
        assert_eq!(
            apt.install_command(&["vim"], true),
            vec!["apt-get", "-y", "install", "vim"]
        );
        assert_eq!(
            apt.remove_command(&["vim"], false),
            vec!["apt-get", "remove", "vim"]
        );
        assert_eq!(
            apt.remove_command(&["vim"], true),
            vec!["apt-get", "-y", "remove", "vim"]
        );
        assert_eq!(
            apt.purge_command(&["vim"], false),
            vec!["apt-get", "purge", "vim"]
        );
        assert_eq!(apt.refresh_command(), vec!["apt-get", "update"]);
        assert_eq!(apt.update_command(false), vec!["apt-get", "update"]);
        assert_eq!(apt.upgrade_command(false), vec!["apt-get", "upgrade"]);
        assert_eq!(
            apt.check_installed_command("vim"),
            vec!["dpkg", "-s", "vim"]
        );
        assert!(!apt.update_includes_upgrade());

        let dnf = PackageManager::Dnf;
        assert_eq!(
            dnf.install_command(&["vim", "curl"], false),
            vec!["dnf", "install", "vim", "curl"]
        );
        assert_eq!(
            dnf.install_command(&["vim", "htop"], true),
            vec!["dnf", "-y", "install", "vim", "htop"]
        );
        assert_eq!(
            dnf.remove_command(&["vim"], false),
            vec!["dnf", "remove", "vim"]
        );
        assert_eq!(
            dnf.remove_command(&["vim", "htop"], true),
            vec!["dnf", "-y", "remove", "vim", "htop"]
        );
        assert_eq!(
            dnf.purge_command(&["vim"], true),
            vec!["dnf", "-y", "remove", "vim"]
        );
        assert_eq!(dnf.refresh_command(), vec!["dnf", "makecache"]);
        assert_eq!(dnf.update_command(false), vec!["dnf", "update"]);
        assert_eq!(dnf.upgrade_command(false), vec!["dnf", "upgrade"]);
        assert_eq!(dnf.check_installed_command("vim"), vec!["rpm", "-q", "vim"]);
        assert!(dnf.update_includes_upgrade());

        let zypper = PackageManager::Zypper;
        assert_eq!(
            zypper.install_command(&["vim", "curl"], false),
            vec!["zypper", "install", "vim", "curl"]
        );
        assert_eq!(
            zypper.install_command(&["vim"], true),
            vec!["zypper", "-y", "install", "vim"]
        );
        assert_eq!(
            zypper.remove_command(&["vim"], false),
            vec!["zypper", "remove", "vim"]
        );
        assert_eq!(
            zypper.purge_command(&["vim"], false),
            vec!["zypper", "remove", "--clean-deps", "vim"]
        );
        assert_eq!(zypper.refresh_command(), vec!["zypper", "refresh"]);
        assert_eq!(zypper.update_command(false), vec!["zypper", "update"]);
        assert_eq!(zypper.upgrade_command(false), vec!["zypper", "update"]);
        assert_eq!(
            zypper.check_installed_command("vim"),
            vec!["rpm", "-q", "vim"]
        );
        assert!(!zypper.update_includes_upgrade());

        let pacman = PackageManager::Pacman;
        assert_eq!(
            pacman.remove_command(&["vim"], false),
            vec!["pacman", "-R", "vim"]
        );
        assert_eq!(
            pacman.install_command(&["vim"], true),
            vec!["pacman", "-S", "--noconfirm", "vim"]
        );
        assert_eq!(
            pacman.remove_command(&["vim"], true),
            vec!["pacman", "-R", "--noconfirm", "vim"]
        );
        assert!(pacman.update_includes_upgrade());

        let apk = PackageManager::Apk;
        assert_eq!(
            apk.install_command(&["vim"], false),
            vec!["apk", "add", "vim"]
        );
        assert_eq!(
            apk.remove_command(&["vim"], false),
            vec!["apk", "del", "vim"]
        );
        assert_eq!(
            apk.purge_command(&["vim"], false),
            vec!["apk", "del", "--purge", "vim"]
        );
        assert_eq!(apk.refresh_command(), vec!["apk", "update"]);
        assert_eq!(apk.update_command(false), vec!["apk", "update"]);
        assert_eq!(apk.upgrade_command(false), vec!["apk", "upgrade"]);
        assert_eq!(
            apk.check_installed_command("vim"),
            vec!["apk", "info", "-e", "vim"]
        );
        assert!(!apk.update_includes_upgrade());

        assert_eq!(
            apt.install_version_command("vim", "2:9.0-1", true, true),
            Some(vec![
                "apt-get".into(),
                "-y".into(),
                "install".into(),
                "--allow-downgrades".into(),
                "vim=2:9.0-1".into(),
            ])
        );
        assert_eq!(
            dnf.install_version_command("vim", "9.0-1", false, true),
            Some(vec!["dnf".into(), "downgrade".into(), "vim-9.0-1".into()])
        );
        assert_eq!(
            zypper.install_version_command("vim", "9.0-1", false, true),
            Some(vec![
                "zypper".into(),
                "install".into(),
                "--oldpackage".into(),
                "vim=9.0-1".into(),
            ])
        );
        assert_eq!(
            apk.install_version_command("vim", "9.0-r0", false, true),
            Some(vec![
                "apk".into(),
                "add".into(),
                "--force-downgrade".into(),
                "vim=9.0-r0".into(),
            ])
        );
        assert!(pacman
            .install_version_command("vim", "9.0-1", false, true)
            .is_none());
    }

    #[test]
    fn test_distro_to_package_manager_mapping() {
        // Test Debian/Ubuntu family maps to Apt
        assert_eq!(Distro::Debian.package_manager(), PackageManager::Apt);
        assert_eq!(Distro::Ubuntu.package_manager(), PackageManager::Apt);
        assert_eq!(Distro::LinuxMint.package_manager(), PackageManager::Apt);
        assert_eq!(Distro::Pop.package_manager(), PackageManager::Apt);

        // Test Fedora/RHEL family maps to Dnf
        assert_eq!(Distro::Fedora.package_manager(), PackageManager::Dnf);
        assert_eq!(Distro::RHEL.package_manager(), PackageManager::Dnf);
        assert_eq!(Distro::CentOS.package_manager(), PackageManager::Dnf);
        assert_eq!(Distro::Rocky.package_manager(), PackageManager::Dnf);
        assert_eq!(Distro::Alma.package_manager(), PackageManager::Dnf);

        // Test Arch family maps to Pacman
        assert_eq!(Distro::Arch.package_manager(), PackageManager::Pacman);
        assert_eq!(Distro::Manjaro.package_manager(), PackageManager::Pacman);
        assert_eq!(
            Distro::EndeavourOS.package_manager(),
            PackageManager::Pacman
        );

        // Test SUSE family maps to Zypper
        assert_eq!(Distro::OpenSUSE.package_manager(), PackageManager::Zypper);
        assert_eq!(Distro::SUSE.package_manager(), PackageManager::Zypper);
        assert_eq!(Distro::SLED.package_manager(), PackageManager::Zypper);
        assert_eq!(Distro::SLES.package_manager(), PackageManager::Zypper);

        // Test Alpine maps to Apk
        assert_eq!(Distro::Alpine.package_manager(), PackageManager::Apk);
    }

    #[test]
    fn test_parse_pacman_upgrade_names() {
        let output = "\
linux 6.1.1-1 -> 6.1.2-1
archlinux-keyring 20240101-1 -> 20240201-1
htop 3.2.0-1 -> 3.3.0-1
";
        let names = PackageManager::parse_pacman_upgrade_names(output);
        assert_eq!(names, vec!["linux", "archlinux-keyring", "htop"]);
    }

    #[test]
    fn test_filter_keyring_packages() {
        let pending = vec![
            "vim".to_string(),
            "archlinux-keyring".to_string(),
            "htop".to_string(),
            "manjaro-keyring".to_string(),
        ];
        assert_eq!(
            PackageManager::filter_keyring_packages(&pending),
            vec!["archlinux-keyring", "manjaro-keyring"]
        );
        assert!(
            PackageManager::filter_keyring_packages(&["vim".to_string(), "htop".to_string()])
                .is_empty()
        );
    }

    #[test]
    fn test_keyring_only_install_command() {
        let cmd = PackageManager::Pacman
            .keyring_only_install_command(&["archlinux-keyring"], false)
            .expect("pacman keyring install");
        assert_eq!(cmd, vec!["pacman", "-S", "--needed", "archlinux-keyring"]);

        let cmd_yes = PackageManager::Pacman
            .keyring_only_install_command(&["archlinux-keyring", "manjaro-keyring"], true)
            .expect("pacman keyring install with noconfirm");
        assert_eq!(
            cmd_yes,
            vec![
                "pacman",
                "-S",
                "--needed",
                "--noconfirm",
                "archlinux-keyring",
                "manjaro-keyring"
            ]
        );

        assert!(PackageManager::Apt
            .keyring_only_install_command(&["archlinux-keyring"], false)
            .is_none());
        assert!(PackageManager::Pacman
            .keyring_only_install_command(&[], false)
            .is_none());
    }

    #[test]
    fn test_list_upgrades_and_sync_commands() {
        assert_eq!(
            PackageManager::Pacman.list_upgrades_command(),
            Some(vec!["pacman".to_string(), "-Qu".to_string()])
        );
        assert_eq!(
            PackageManager::Pacman.sync_databases_command(),
            Some(vec!["pacman".to_string(), "-Sy".to_string()])
        );
        assert!(PackageManager::Apt.list_upgrades_command().is_none());
        assert!(PackageManager::Apt.sync_databases_command().is_none());
    }
}
