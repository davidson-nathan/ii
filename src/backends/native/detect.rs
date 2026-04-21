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

impl PackageManager {
    /// Generate the command to install packages
    pub fn install_command(&self, packages: &[&str]) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                let mut cmd = vec![
                    "apt-get".to_string(),
                    "install".to_string(),
                    "-y".to_string(),
                ];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Dnf => {
                let mut cmd = vec!["dnf".to_string(), "install".to_string(), "-y".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Pacman => {
                let mut cmd = vec![
                    "pacman".to_string(),
                    "-S".to_string(),
                    "--noconfirm".to_string(),
                ];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Zypper => {
                let mut cmd = vec![
                    "zypper".to_string(),
                    "install".to_string(),
                    "-y".to_string(),
                ];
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

    /// Generate the command to remove packages
    pub fn remove_command(&self, packages: &[&str]) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                let mut cmd = vec![
                    "apt-get".to_string(),
                    "remove".to_string(),
                    "-y".to_string(),
                ];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Dnf => {
                let mut cmd = vec!["dnf".to_string(), "remove".to_string(), "-y".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Pacman => {
                let mut cmd = vec![
                    "pacman".to_string(),
                    "-R".to_string(),
                    "--noconfirm".to_string(),
                ];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Zypper => {
                let mut cmd = vec!["zypper".to_string(), "remove".to_string(), "-y".to_string()];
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

    /// Generate the command to update all packages
    pub fn update_command(&self) -> Vec<String> {
        match self {
            PackageManager::Apt => vec!["apt-get".to_string(), "update".to_string()],
            PackageManager::Dnf => vec!["dnf".to_string(), "update".to_string(), "-y".to_string()],
            PackageManager::Pacman => vec!["pacman".to_string(), "-Syu".to_string()],
            PackageManager::Zypper => vec!["zypper".to_string(), "update".to_string()],
            PackageManager::Apk => vec!["apk".to_string(), "update".to_string()],
        }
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

    /// Generate the command to upgrade all packages
    pub fn upgrade_command(&self) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                vec![
                    "apt-get".to_string(),
                    "upgrade".to_string(),
                    "-y".to_string(),
                ]
            }
            PackageManager::Dnf => {
                vec!["dnf".to_string(), "upgrade".to_string(), "-y".to_string()]
            }
            PackageManager::Pacman => {
                vec![
                    "pacman".to_string(),
                    "-Su".to_string(),
                    "--noconfirm".to_string(),
                ]
            }
            PackageManager::Zypper => {
                vec!["zypper".to_string(), "update".to_string()]
            }
            PackageManager::Apk => {
                vec!["apk".to_string(), "upgrade".to_string()]
            }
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

    /// Generate the command to purge packages (remove including configuration files)
    pub fn purge_command(&self, packages: &[&str]) -> Vec<String> {
        match self {
            PackageManager::Apt => {
                let mut cmd = vec!["apt-get".to_string(), "purge".to_string(), "-y".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Dnf => {
                let mut cmd = vec!["dnf".to_string(), "remove".to_string(), "-y".to_string()];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Pacman => {
                let mut cmd = vec![
                    "pacman".to_string(),
                    "-Rns".to_string(),
                    "--noconfirm".to_string(),
                ];
                cmd.extend(packages.iter().map(|s| s.to_string()));
                cmd
            }
            PackageManager::Zypper => {
                let mut cmd = vec![
                    "zypper".to_string(),
                    "remove".to_string(),
                    "--clean-deps".to_string(),
                ];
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distro_detection() {
        // This test would need mock /etc/os-release
        // For now, just verify the enum variants exist
        let _ = Distro::Debian;
        let _ = Distro::Ubuntu;
        let _ = Distro::Arch;
    }

    #[test]
    fn test_package_manager_commands() {
        let apt = PackageManager::Apt;
        assert_eq!(
            apt.install_command(&["vim", "curl"]),
            vec!["apt-get", "install", "-y", "vim", "curl"]
        );

        let pacman = PackageManager::Pacman;
        assert_eq!(
            pacman.remove_command(&["vim"]),
            vec!["pacman", "-R", "--noconfirm", "vim"]
        );
    }
}
