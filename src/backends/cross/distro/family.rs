//! Debian, Fedora, and openSUSE cross-format backends.

use std::path::Path;

use super::managed;
use super::{CrossDistroBackend, RepoConfig};
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;

fn local_name(path: &Path, format: &str) -> String {
    let fallback = format!("package.{}", format);
    path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(&fallback)
        .trim_end_matches(if format == "zst" {
            ".pkg.tar.zst"
        } else {
            ".deb"
        })
        .trim_end_matches(if format == "rpm" { ".rpm" } else { "" })
        .split('-')
        .next()
        .unwrap_or("package")
        .to_string()
}

/// Identity (name, version) derived from an Arch package filename.
///
/// The extract-managed ZST installer installs into the directory derived from
/// this identity, so callers that track installs must use the same derivation.
pub(crate) fn zst_identity(path: &Path) -> (String, String) {
    let fallback = local_name(path, "zst");
    let stem = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .trim_end_matches(".pkg.tar.zst");
    let parts: Vec<&str> = stem.rsplitn(4, '-').collect();
    if parts.len() == 4 {
        (parts[3].to_string(), parts[2].to_string())
    } else {
        (fallback, "unknown".to_string())
    }
}

fn repo_filename(url: &str, format: &str) -> Result<String> {
    let filename = url
        .rsplit('/')
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or(if format == "zst" {
            "package.pkg.tar.zst"
        } else {
            "package"
        });
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(IiError::SecurityError {
            reason: "repository artifact filename is unsafe".to_string(),
            context: filename.to_string(),
        });
    }
    Ok(filename.to_string())
}

fn repo_install(
    family: Family,
    config: &Config,
    package_url: &str,
    package_name: &str,
    package_version: &str,
    prompt_behavior: PromptBehavior,
    package_meta: Option<&PackageInfo>,
) -> Result<()> {
    let format = if package_url.to_ascii_lowercase().contains(".rpm") {
        "rpm"
    } else if package_url.to_ascii_lowercase().contains(".deb") {
        "deb"
    } else {
        "zst"
    };
    let filename = repo_filename(package_url, format)?;
    let path = managed::download_repo_artifact(
        config,
        package_url,
        &filename,
        package_meta.and_then(|meta| meta.sha256.as_deref()),
    )?;
    install_format(
        family,
        format,
        config,
        &path,
        package_name,
        package_version,
        prompt_behavior,
    )
}

fn install_format(
    family: Family,
    format: &str,
    config: &Config,
    package_path: &Path,
    package_name: &str,
    package_version: &str,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    match (family, format) {
        (Family::Debian, "deb") => {
            managed::install_native_debian(config, package_path, prompt_behavior).map(|_| ())
        }
        (Family::Fedora, "rpm") => {
            managed::install_native_fedora(config, package_path, prompt_behavior).map(|_| ())
        }
        (Family::OpenSuse, "rpm") => {
            managed::install_native_opensuse(config, package_path, prompt_behavior).map(|_| ())
        }
        (Family::Debian, "rpm")
        | (Family::Debian, "zst")
        | (Family::Fedora, "deb")
        | (Family::Fedora, "zst")
        | (Family::OpenSuse, "deb")
        | (Family::OpenSuse, "zst") => managed::install_foreign(
            format,
            config,
            package_path,
            package_name,
            package_version,
            prompt_behavior,
        )
        .map(|_| ()),
        _ => Err(IiError::UnsupportedOperation(format!(
            "unsupported {} package format '{}'",
            family.label(),
            format
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Debian,
    Fedora,
    OpenSuse,
}

impl Family {
    fn label(self) -> &'static str {
        match self {
            Self::Debian => "Debian/Ubuntu",
            Self::Fedora => "Fedora/RHEL",
            Self::OpenSuse => "openSUSE",
        }
    }
}

macro_rules! family_backend {
    ($name:ident, $family:expr, $label:expr) => {
        pub struct $name;

        impl CrossDistroBackend for $name {
            fn distro_label(&self) -> &'static str {
                $label
            }

            fn supports_current_distro(&self) -> bool {
                true
            }

            fn install_native(
                &self,
                config: &Config,
                package_path: &Path,
                prompt_behavior: PromptBehavior,
            ) -> Result<()> {
                match $family {
                    Family::Debian => {
                        managed::install_native_debian(config, package_path, prompt_behavior)
                    }
                    Family::Fedora => {
                        managed::install_native_fedora(config, package_path, prompt_behavior)
                    }
                    Family::OpenSuse => {
                        managed::install_native_opensuse(config, package_path, prompt_behavior)
                    }
                }
            }

            fn install_cross_repo(
                &self,
                config: &Config,
                _repo: &RepoConfig,
                package_url: &str,
                package_name: &str,
                package_version: &str,
                prompt_behavior: PromptBehavior,
                package_meta: Option<&PackageInfo>,
            ) -> Result<()> {
                repo_install(
                    $family,
                    config,
                    package_url,
                    package_name,
                    package_version,
                    prompt_behavior,
                    package_meta,
                )
            }

            fn install_cross_deb(
                &self,
                config: &Config,
                package_path: &Path,
                package_name: &str,
                package_version: &str,
                prompt_behavior: PromptBehavior,
                _package_meta: Option<&PackageInfo>,
            ) -> Result<()> {
                install_format(
                    $family,
                    "deb",
                    config,
                    package_path,
                    package_name,
                    package_version,
                    prompt_behavior,
                )
            }

            fn install_cross_rpm(
                &self,
                config: &Config,
                package_path: &Path,
                package_name: &str,
                package_version: &str,
                prompt_behavior: PromptBehavior,
                _package_meta: Option<&PackageInfo>,
            ) -> Result<()> {
                install_format(
                    $family,
                    "rpm",
                    config,
                    package_path,
                    package_name,
                    package_version,
                    prompt_behavior,
                )
            }

            fn install_cross_zst(
                &self,
                config: &Config,
                package_path: &Path,
                prompt_behavior: PromptBehavior,
            ) -> Result<()> {
                let (name, version) = zst_identity(package_path);
                install_format(
                    $family,
                    "zst",
                    config,
                    package_path,
                    &name,
                    &version,
                    prompt_behavior,
                )
            }
        }
    };
}

family_backend!(DebianBackend, Family::Debian, "Debian/Ubuntu");
family_backend!(FedoraBackend, Family::Fedora, "Fedora/RHEL");
family_backend!(OpenSuseBackend, Family::OpenSuse, "openSUSE");

#[cfg(test)]
mod tests {
    use super::{zst_identity, DebianBackend, FedoraBackend, OpenSuseBackend};
    use crate::backends::cross::distro::CrossDistroBackend;
    use std::path::Path;

    #[test]
    fn family_backends_are_dispatchable() {
        assert!(DebianBackend.supports_current_distro());
        assert!(FedoraBackend.supports_current_distro());
        assert!(OpenSuseBackend.supports_current_distro());
        assert_eq!(DebianBackend.distro_label(), "Debian/Ubuntu");
        assert_eq!(FedoraBackend.distro_label(), "Fedora/RHEL");
        assert_eq!(OpenSuseBackend.distro_label(), "openSUSE");
    }

    #[test]
    fn zst_identity_parses_standard_arch_names() {
        let (name, version) = zst_identity(Path::new("firefox-133.0.1-1-x86_64.pkg.tar.zst"));
        assert_eq!(name, "firefox");
        assert_eq!(version, "133.0.1");
    }

    #[test]
    fn zst_identity_falls_back_for_unusual_names() {
        let (name, version) = zst_identity(Path::new("myapp.pkg.tar.zst"));
        assert_eq!(name, "myapp");
        assert_eq!(version, "unknown");
    }
}
