use std::path::Path;

use crate::config::RepoConfig;
use crate::error::{IiError, Result};

/// Validate a name for use in PKGBUILD generation
/// Stricter than general package name validation
fn validate_pkgbuild_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(IiError::InvalidPackageName(
            "Name cannot be empty for PKGBUILD".to_string()
        ));
    }
    
    // Stricter validation for PKGBUILD generation
    // Only allow alphanumeric, hyphens, underscores, and periods
    if !name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.') {
        return Err(IiError::InvalidPackageName(
            format!("Name '{}' contains invalid characters for PKGBUILD (only alphanumeric, '-', '_', '.' allowed)", name)
        ));
    }
    
    // Check for path traversal sequences
    if name.contains("..") || name.starts_with('/') {
        return Err(IiError::InvalidPackageName(
            format!("Name '{}' contains path traversal pattern", name)
        ));
    }
    
    Ok(())
}

/// PKGBUILD generator for creating Arch Linux packages from various sources
#[derive(Debug, Clone)]
pub struct PkgBuildGenerator;

/// Options for PKGBUILD generation
#[derive(Debug, Clone)]
pub struct PkgBuildOptions {
    pub pkgname: String,
    pub pkgver: String,
    pub pkgrel: u32,
    pub pkgdesc: String,
    pub arch: Vec<String>,
    pub url: String,
    pub license: Vec<String>,
    pub options: Vec<String>,
    pub source: Vec<String>,
    pub sha256sums: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub depends: Vec<String>,
}

impl Default for PkgBuildOptions {
    fn default() -> Self {
        Self {
            pkgname: String::new(),
            pkgver: String::new(),
            pkgrel: 1,
            pkgdesc: String::new(),
            arch: vec!["x86_64".to_string()],
            url: String::new(),
            license: vec!["GPL".to_string()],
            options: vec!["!strip".to_string()],
            source: Vec::new(),
            sha256sums: Vec::new(),
            provides: Vec::new(),
            conflicts: Vec::new(),
            depends: Vec::new(),
        }
    }
}

impl PkgBuildGenerator {
    /// Generate a PKGBUILD for a DEB package
    pub fn generate_deb_pkgbuild(
        pkg_name: &str,
        pkg_info: &crate::repo::manager::PackageInfo,
        deb_path: &Path,
    ) -> Result<String> {
        let mut options = PkgBuildOptions::default();
        options.pkgname = format!("{}-deb", pkg_name);
        options.pkgver = extract_version(&pkg_info.version);
        options.pkgdesc = format!("DEB package: {} (converted from DEB)", pkg_name);
        options.url = pkg_info.url.clone();
        options.source = vec![format!("file://{}", deb_path.display())];
        options.sha256sums = vec!["SKIP".to_string()]; // Will be computed by makepkg

        // Use dependencies extracted from DEB metadata
        options.depends = pkg_info.dependencies.clone();

        // Warn if no dependencies are specified
        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. This may cause runtime issues. \
                Consider using tools like 'dpkg -I {}' to extract real dependencies.",
                pkg_name,
                deb_path.display()
            );
        }

        Ok(options.render())
    }

    /// Generate a PKGBUILD for an RPM package
    pub fn generate_rpm_pkgbuild(
        pkg_name: &str,
        pkg_info: &crate::repo::manager::PackageInfo,
        rpm_path: &Path,
    ) -> Result<String> {
        let mut options = PkgBuildOptions::default();
        options.pkgname = format!("{}-rpm", pkg_name);
        options.pkgver = extract_version(&pkg_info.version);
        options.pkgdesc = format!("RPM package: {} (converted from RPM)", pkg_name);
        options.url = pkg_info.url.clone();
        options.source = vec![format!("file://{}", rpm_path.display())];
        options.sha256sums = vec!["SKIP".to_string()];
        
        // Use dependencies extracted from RPM metadata
        options.depends = pkg_info.dependencies.clone();

        // Warn if no dependencies are specified
        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. This may cause runtime issues. \
                Consider using tools like 'rpm -qpR {}' to extract real dependencies.",
                pkg_name,
                rpm_path.display()
            );
        }

        Ok(options.render())
    }

    /// Generate a PKGBUILD for a tarball
    pub fn generate_tarball_pkgbuild(
        pkg_name: &str,
        pkg_info: &crate::repo::manager::PackageInfo,
        tarball_path: &Path,
    ) -> Result<String> {
        let mut options = PkgBuildOptions::default();
        options.pkgname = pkg_name.to_string();
        options.pkgver = pkg_info.version.clone();
        options.pkgdesc = format!("Package: {} (built from tarball)", pkg_name);
        options.url = pkg_info.url.clone();
        options.source = vec![format!("file://{}", tarball_path.display())];
        options.sha256sums = vec!["SKIP".to_string()];

        // Warn if no dependencies are specified
        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. This may cause runtime issues. \
                Consider manually specifying dependencies in the PKGBUILD.",
                pkg_name
            );
        }

        Ok(options.render())
    }

    /// Generate a generic PKGBUILD from source URL
    pub fn generate_from_source(
        pkg_name: &str,
        source_url: &str,
        version: &str,
    ) -> Result<String> {
        let mut options = PkgBuildOptions::default();
        options.pkgname = pkg_name.to_string();
        options.pkgver = version.to_string();
        options.pkgdesc = format!("Package: {} (built from source)", pkg_name);
        options.url = source_url.to_string();
        options.source = vec![source_url.to_string()];
        options.sha256sums = vec!["SKIP".to_string()];

        // Warn if no dependencies are specified
        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. This may cause runtime issues. \
                Consider manually specifying dependencies in the PKGBUILD.",
                pkg_name
            );
        }

        Ok(options.render())
    }

    /// Generate a PKGBUILD from a foreign package (DEB, RPM, or local file)
    pub fn generate_from_foreign(
        pkg_name: &str,
        version: &str,
        source_url: &str,
        pkg_path: &Path,
        repo: &RepoConfig,
        dependencies: &[String],
    ) -> Result<String> {
        // Validate package name before PKGBUILD generation
        validate_pkgbuild_name(pkg_name)?;
        validate_pkgbuild_name(&repo.name)?;
        
        let mut options = PkgBuildOptions::default();
        
        // Standardize package name with distro origin and repo name prefix
        // Format: ii-{distro}-{repo_name}-{pkg_name}
        let distro_origin = get_distro_origin(&repo.repo_type);
        options.pkgname = format!("ii-{}-{}-{}", distro_origin, repo.name, pkg_name);
        options.pkgver = version.to_string();
        options.pkgdesc = format!("Foreign package: {} (converted for Arch from {})", pkg_name, distro_origin);
        options.url = source_url.to_string();
        options.source = vec![format!("file://{}", pkg_path.display())];
        options.sha256sums = vec!["SKIP".to_string()];

        // Add provides to allow replacing the original package
        options.provides = vec![format!("{}", pkg_name)];
        options.conflicts = vec![format!("{}", pkg_name)];

        // Add package source info to pkgdesc
        options.pkgdesc = format!(
            "{} - converted from {:?} repository",
            options.pkgdesc,
            repo.name
        );

        // Use provided dependencies
        options.depends = dependencies.to_vec();

        // Warn if no dependencies are specified
        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. This may cause runtime issues. \
                Consider manually specifying dependencies in the PKGBUILD.",
                pkg_name
            );
        }

        Ok(options.render())
    }
}

impl PkgBuildOptions {
    /// Render the PKGBUILD as a string
    pub fn render(&self) -> String {
        let mut pkgbuild = String::new();

        pkgbuild.push_str(&format!("pkgname={}\n", self.pkgname));
        pkgbuild.push_str(&format!("pkgver={}\n", self.pkgver));
        pkgbuild.push_str(&format!("pkgrel={}\n", self.pkgrel));
        pkgbuild.push_str(&format!("pkgdesc=\"{}\"\n", self.pkgdesc));
        pkgbuild.push_str(&format!("url=\"{}\"\n", self.url));
        pkgbuild.push_str(&format!("arch={}\n", format_array(&self.arch)));
        pkgbuild.push_str(&format!("license={}\n", format_array(&self.license)));
        pkgbuild.push_str(&format!("options={}\n", format_array(&self.options)));

        if !self.source.is_empty() {
            pkgbuild.push_str(&format!("source={}\n", format_array(&self.source)));
        }

        if !self.sha256sums.is_empty() {
            pkgbuild.push_str(&format!("sha256sums={}\n", format_array(&self.sha256sums)));
        }

        if !self.provides.is_empty() {
            pkgbuild.push_str(&format!("provides={}\n", format_array(&self.provides)));
        }

        if !self.conflicts.is_empty() {
            pkgbuild.push_str(&format!("conflicts={}\n", format_array(&self.conflicts)));
        }

        if !self.depends.is_empty() {
            pkgbuild.push_str(&format!("depends={}\n", format_array(&self.depends)));
        }

        pkgbuild.push_str("\nbuild() {\n");
        pkgbuild.push_str("    cd \"$srcdir\"\n");
        pkgbuild.push_str("    # Extract the source package\n");
        pkgbuild.push_str("    for source in \"${source[@]}\"; do\n");
        pkgbuild.push_str("        case \"$source\" in\n");
        pkgbuild.push_str("            *.deb)\n");
        pkgbuild.push_str("                bsdtar -xf \"$srcdir\"/$(basename \"$source\")\n");
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("            *.rpm)\n");
        pkgbuild.push_str("                bsdtar -xf \"$srcdir\"/$(basename \"$source\")\n");
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("            *.tar.*|*.tgz)\n");
        pkgbuild.push_str("                bsdtar -xf \"$srcdir\"/$(basename \"$source\")\n");
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("        esac\n");
        pkgbuild.push_str("    done\n");
        pkgbuild.push_str("}\n\n");

        pkgbuild.push_str("check() {\n");
        pkgbuild.push_str("    # No tests to run for binary packages\n");
        pkgbuild.push_str("    true\n");
        pkgbuild.push_str("}\n\n");

        pkgbuild.push_str("package() {\n");
        pkgbuild.push_str("    cd \"$srcdir\"\n");
        pkgbuild.push_str("    # Install package contents\n");
        pkgbuild.push_str("    for source in \"${source[@]}\"; do\n");
        pkgbuild.push_str("        case \"$source\" in\n");
        pkgbuild.push_str("            *.deb)\n");
        pkgbuild.push_str("                # Extract DEB data.tar.* to pkgdir\n");
        pkgbuild.push_str("                for data_tar in \"$srcdir\"/data.tar.*; do\n");
        pkgbuild.push_str("                    if [ -f \"$data_tar\" ]; then\n");
        pkgbuild.push_str("                        bsdtar -xf \"$data_tar\" -C \"$pkgdir\"\n");
        pkgbuild.push_str("                        break\n");
        pkgbuild.push_str("                    fi\n");
        pkgbuild.push_str("                done\n");
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("            *.rpm)\n");
        pkgbuild.push_str("                # Extract RPM contents to pkgdir\n");
        pkgbuild.push_str("                bsdtar -xf \"$srcdir\"/$(basename \"$source\") -C \"$pkgdir\"\n");
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("            *.tar.*|*.tgz)\n");
        pkgbuild.push_str("                # Extract tarball contents to pkgdir\n");
        pkgbuild.push_str("                bsdtar -xf \"$srcdir\"/$(basename \"$source\") -C \"$pkgdir\"\n");
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("        esac\n");
        pkgbuild.push_str("    done\n");
        pkgbuild.push_str("}\n");

        pkgbuild
    }
}

/// Format an array as a bash array
fn format_array(arr: &[String]) -> String {
    if arr.is_empty() {
        "()".to_string()
    } else {
        format!("({})", arr.join(" "))
    }
}

/// Extract version from full version string
fn extract_version(full_version: &str) -> String {
    // Remove epoch and release if present
    // e.g., "1.2.3-4" -> "1.2.3"
    full_version.split('-').next().unwrap_or(full_version).to_string()
}

/// Get distro origin from repo type
fn get_distro_origin(repo_type: &crate::config::RepoType) -> &'static str {
    match repo_type {
        crate::config::RepoType::Deb { .. } => "deb",
        crate::config::RepoType::Rpm { .. } => "rpm",
        crate::config::RepoType::Tarball { .. } => "tarball",
    }
}

/// Infer dependencies from DEB package name
///
/// NOTE: This function returns an empty list. Dependency inference from package names
/// is unreliable and can lead to missing dependencies or incorrect package installations.
///
/// For accurate dependency information, users should:
/// 1. Manually specify dependencies in the PKGBUILD
/// 2. Use tools like `dpkg -I package.deb` to extract real dependencies from DEB files
/// 3. Consider using `debtap` or similar tools for proper DEB to Arch conversion
fn infer_deb_depends(_pkg_name: &str) -> Vec<String> {
    // Return empty dependencies to avoid incorrect inference
    // Users should manually specify dependencies in the PKGBUILD
    Vec::new()
}

/// Infer dependencies from RPM package name
///
/// NOTE: This function returns an empty list. Dependency inference from package names
/// is unreliable and can lead to missing dependencies or incorrect package installations.
///
/// For accurate dependency information, users should:
/// 1. Manually specify dependencies in the PKGBUILD
/// 2. Use tools like `rpm -qpR package.rpm` to extract real dependencies from RPM files
/// 3. Consider using `rpm2cpio` or similar tools for proper RPM to Arch conversion
fn infer_rpm_depends(_pkg_name: &str) -> Vec<String> {
    // Return empty dependencies to avoid incorrect inference
    // Users should manually specify dependencies in the PKGBUILD
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pkgbuild_options_render() {
        let options = PkgBuildOptions {
            pkgname: "test-package".to_string(),
            pkgver: "1.0.0".to_string(),
            pkgrel: 1,
            pkgdesc: "A test package".to_string(),
            arch: vec!["x86_64".to_string()],
            url: "https://example.com".to_string(),
            license: vec!["MIT".to_string()],
            options: vec!["!strip".to_string()],
            source: vec!["https://example.com/source.tar.gz".to_string()],
            sha256sums: vec!["abc123".to_string()],
            provides: vec![],
            conflicts: vec![],
            depends: vec!["dep1".to_string(), "dep2".to_string()],
        };

        let pkgbuild = options.render();

        assert!(pkgbuild.contains("pkgname=test-package"));
        assert!(pkgbuild.contains("pkgver=1.0.0"));
        assert!(pkgbuild.contains("pkgdesc=\"A test package\""));
        assert!(pkgbuild.contains("depends=(dep1 dep2)"));
    }

    #[test]
    fn test_extract_version() {
        assert_eq!(extract_version("1.2.3-4"), "1.2.3");
        assert_eq!(extract_version("1.2.3"), "1.2.3");
        assert_eq!(extract_version("1.0.0-beta-1"), "1.0.0");
    }
}
