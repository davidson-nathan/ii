use super::CrossRepoBackend;
use crate::app::common::updater::UpdateInfo;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;
use crate::core::repository_service::RepositoryService;
use crate::infra::command::run_command_with_status;
use std::sync::{Arc, Mutex};

pub struct ArchBackend;

impl CrossRepoBackend for ArchBackend {
    fn distro_label(&self) -> &'static str {
        "Arch Linux"
    }

    fn install_cross_repo_package(
        &self,
        config: &Config,
        repo: &RepoConfig,
        pkg_info: &PackageInfo,
    ) -> Result<()> {
        let build_dir = config
            .build_root
            .join(format!("ii-cross-{}", pkg_info.name));
        std::fs::create_dir_all(&build_dir)?;

        let _update_info = UpdateInfo {
            name: pkg_info.name.clone(),
            current_version: pkg_info.version.clone(),
            latest_version: pkg_info.version.clone(),
            repo_name: repo.name.clone(),
            repo_type: format!("{:?}", repo.repo_type),
            package_info: pkg_info.clone(),
        };

        // Create RepositoryService for generate_pkgbuild_for_cross
        let db_conn = crate::core::db::open(&config.db_path)?;
        let _repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content = super::super::generate_pkgbuild_for_cross(
            pkg_info,
            &std::path::PathBuf::from("/opt/ii/apps"),
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        let existing_pkg = std::fs::read_dir(&build_dir)?
            .filter_map(|r| r.ok())
            .find(|entry| {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                name.ends_with(".pkg.tar") || name.ends_with(".pkg.tar.zst")
            });

        let out = crate::cli::output::Output::new();
        let built_pkg = if let Some(entry) = existing_pkg {
            out.info(format!(
                "Using existing built package: {}",
                entry.path().display()
            ));
            entry.path()
        } else {
            crate::cli::render::non_native::phase(
                &out,
                crate::cli::render::non_native::OpPhase::Converting,
                Some("building package"),
            );
            crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?
        };

        out.info(format!("Package ready: {}", built_pkg.display()));

        let built_pkg_str = built_pkg
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(built_pkg.clone()))?;
        run_command_with_status(
            std::process::Command::new("sudo").args(["pacman", "-U", "--noconfirm", built_pkg_str]),
            "pacman -U",
        )
    }
}
