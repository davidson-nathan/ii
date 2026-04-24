use crate::backends::native::detect::Distro;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;

pub mod arch;

/// Macro to generate stub backend implementations
///
/// This macro reduces code duplication by generating identical backend
/// implementations for distributions that don't have cross-repo support yet.
macro_rules! stub_backend {
    ($name:ident, $label:expr) => {
        pub struct $name;

        impl CrossRepoBackend for $name {
            fn distro_label(&self) -> &'static str {
                $label
            }

            fn install_cross_repo_package(
                &self,
                _config: &Config,
                _repo: &RepoConfig,
                _pkg_info: &PackageInfo,
            ) -> Result<()> {
                Err(planned_backend_error($label))
            }
        }
    };
}

// Generate all stub backends
stub_backend!(AlpineBackend, "Alpine");
stub_backend!(AlmaBackend, "Alma");
stub_backend!(CentosBackend, "CentOS");
stub_backend!(DebianBackend, "Debian");
stub_backend!(FedoraBackend, "Fedora");
stub_backend!(LinuxMintBackend, "Linux Mint");
stub_backend!(OpenSuseBackend, "openSUSE");
stub_backend!(PopOsBackend, "Pop!_OS");
stub_backend!(RhelBackend, "RHEL");
stub_backend!(RockyBackend, "Rocky Linux");
stub_backend!(SledBackend, "SLED");
stub_backend!(SlesBackend, "SLES");
stub_backend!(SuseBackend, "SUSE");
stub_backend!(UbuntuBackend, "Ubuntu");

pub trait CrossRepoBackend: Send + Sync {
    fn distro_label(&self) -> &'static str;

    fn install_cross_repo_package(
        &self,
        config: &Config,
        repo: &RepoConfig,
        pkg_info: &PackageInfo,
    ) -> Result<()>;
}

pub fn backend_for_current_distro() -> Result<Box<dyn CrossRepoBackend>> {
    let distro = Distro::detect()?;
    let backend: Box<dyn CrossRepoBackend> = match distro {
        Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => Box::new(arch::ArchBackend),
        Distro::Debian => Box::new(DebianBackend),
        Distro::Ubuntu => Box::new(UbuntuBackend),
        Distro::LinuxMint => Box::new(LinuxMintBackend),
        Distro::Pop => Box::new(PopOsBackend),
        Distro::Fedora => Box::new(FedoraBackend),
        Distro::RHEL => Box::new(RhelBackend),
        Distro::CentOS => Box::new(CentosBackend),
        Distro::Rocky => Box::new(RockyBackend),
        Distro::Alma => Box::new(AlmaBackend),
        Distro::OpenSUSE => Box::new(OpenSuseBackend),
        Distro::SUSE => Box::new(SuseBackend),
        Distro::SLED => Box::new(SledBackend),
        Distro::SLES => Box::new(SlesBackend),
        Distro::Alpine => Box::new(AlpineBackend),
    };

    Ok(backend)
}

pub(super) fn planned_backend_error(distro: &str) -> IiError {
    IiError::UnsupportedOperation(format!(
        "Cross-repo install backend for {} is not implemented yet. \
         Currently supported: Arch Linux/Manjaro/EndeavourOS via PKGBUILD + pacman -U.",
        distro
    ))
}
