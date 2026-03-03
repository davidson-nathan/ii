use super::CrossRepoBackend;
use crate::app::updater::UpdateInfo;
use crate::backends::cross::manager::PackageInfo;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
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

        let update_info = UpdateInfo {
            name: pkg_info.name.clone(),
            current_version: pkg_info.version.clone(),
            latest_version: pkg_info.version.clone(),
            repo_name: repo.name.clone(),
            repo_type: super::super::repo_type_for_history(&repo.repo_type).to_string(),
            package_info: pkg_info.clone(),
        };

        // Create RepositoryService for generate_pkgbuild_for_cross
        let db_conn = rusqlite::Connection::open(&config.db_path)
            .map_err(|e| crate::core::errors::IiError::DatabaseError(e))?;
        let repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content = super::super::generate_pkgbuild_for_cross(
            config,
            pkg_info,
            &update_info,
            &repository_service,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        let existing_pkg = std::fs::read_dir(&build_dir)?
            .filter_map(|r| r.ok())
            .find(|entry| {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                name.ends_with(".pkg.tar") || name.ends_with(".pkg.tar.zst")
            });

        let built_pkg = if let Some(entry) = existing_pkg {
            println!("Using existing built package: {}", entry.path().display());
            entry.path()
        } else {
            println!("Building package...");
            crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?
        };

        println!("Package ready: {}", built_pkg.display());

        let built_pkg_str = built_pkg
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(built_pkg.clone()))?;
        run_command_with_status(
            std::process::Command::new("sudo").args(["pacman", "-U", "--noconfirm", built_pkg_str]),
            "pacman -U",
        )
    }
}
