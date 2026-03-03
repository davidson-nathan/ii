//! Build command handler

use crate::builder::MakepkgBuilder;
use crate::config::Config;
use crate::core::errors::Result;
use std::path::Path;

/// Build a package from source
pub fn cmd_build(_config: &Config, path: &Path, install: bool) -> Result<()> {
    tracing::info!("Building package from {}", path.display());

    if !path.exists() {
        return Err(crate::core::errors::IiError::FileNotFound(
            path.to_path_buf(),
        ));
    }

    // Canonicalize to resolve any symlinks or ../
    let canonical_path = path
        .canonicalize()
        .map_err(crate::core::errors::IiError::IoError)?;

    // Verify PKGBUILD exists
    let pkgbuild_path = canonical_path.join("PKGBUILD");
    if !pkgbuild_path.exists() {
        return Err(crate::core::errors::IiError::BuildFailed(
            "PKGBUILD not found in specified path".to_string(),
        ));
    }

    // Build package using makepkg
    if install {
        MakepkgBuilder::build_and_install(&pkgbuild_path, true)?;
        tracing::info!("Package built and installed successfully");
    } else {
        let pkg_path = MakepkgBuilder::build(&pkgbuild_path, true)?;
        tracing::info!("Package built successfully: {}", pkg_path.display());
    }

    Ok(())
}
