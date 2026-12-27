use std::path::Path;

use crate::config::RepoConfig;
use crate::core::errors::{IiError, Result};

/// Validate a name for use in PKGBUILD generation
/// Stricter than general package name validation
fn validate_pkgbuild_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(IiError::InvalidPackageName(
            "Name cannot be empty for PKGBUILD".to_string(),
        ));
    }

    // Stricter validation for PKGBUILD generation
    // Only allow alphanumeric, hyphens, underscores, and periods
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err(IiError::InvalidPackageName(
            format!("Name '{}' contains invalid characters for PKGBUILD (only alphanumeric, '-', '_', '.' allowed)", name)
        ));
    }

    // Check for path traversal sequences
    if name.contains("..") || name.starts_with('/') {
        return Err(IiError::InvalidPackageName(format!(
            "Name '{}' contains path traversal pattern",
            name
        )));
    }

    Ok(())
}

/// Validate a package version for PKGBUILD generation.
/// Allows alphanumeric plus `.`, `-`, `+`, `_` (Arch version conventions).
fn validate_pkgbuild_version(version: &str) -> Result<()> {
    if version.is_empty() {
        return Err(IiError::ValidationError(
            "Version cannot be empty for PKGBUILD".to_string(),
        ));
    }

    if !version
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
    {
        return Err(IiError::ValidationError(format!(
            "Version '{}' contains invalid characters for PKGBUILD (only alphanumeric, '.', '-', '+', '_' allowed)",
            version
        )));
    }

    Ok(())
}

/// Quote a value intended for an unquoted bash assignment token (pkgname/pkgver).
/// Only a conservative charset is passed through; anything else is single-quoted.
fn shell_quote_unquoted(value: &str) -> String {
    if value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '/' | ':' | '~'))
    {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

/// Quote a value that may contain arbitrary text (pkgdesc/url). Always single-quote.
fn shell_quote_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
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
    pub replaces: Vec<String>,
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
            replaces: Vec::new(),
            depends: Vec::new(),
        }
    }
}

impl PkgBuildGenerator {
    /// Generate a PKGBUILD for a DEB package
    pub fn generate_deb_pkgbuild(
        pkg_name: &str,
        pkg_info: &crate::core::models::package_info::PackageInfo,
        deb_path: &Path,
    ) -> Result<String> {
        use crate::backends::cross::foreign_meta::{ForeignFormat, ForeignPackageMeta};

        let meta = ForeignPackageMeta::resolve(deb_path, Some(pkg_info), ForeignFormat::Deb);
        // Prefer caller name (repo/spec) when valid; otherwise resolved file name.
        let name = if crate::backends::cross::foreign_meta::is_placeholder_name(pkg_name) {
            meta.name.clone()
        } else {
            pkg_name.to_string()
        };
        validate_pkgbuild_name(&name)?;
        validate_pkgbuild_version(&meta.version)?;

        let sha256sums = match &meta.sha256 {
            Some(sum) if !sum.is_empty() => vec![sum.clone()],
            _ => vec!["SKIP".to_string()],
        };
        let arch = meta
            .arch
            .clone()
            .map(|a| vec![a])
            .unwrap_or_else(|| vec!["x86_64".to_string()]);
        let license = meta
            .license
            .clone()
            .map(|l| vec![l])
            .unwrap_or_else(|| vec!["custom".to_string()]);

        let depends = crate::builder::map_foreign_deps_for_arch(
            &meta.dependencies,
            crate::builder::ForeignDepSource::Deb,
        );

        let options = PkgBuildOptions {
            pkgname: name.clone(),
            pkgver: meta.version.clone(),
            pkgdesc: meta.pkgdesc(ForeignFormat::Deb),
            url: meta.pkgbuild_url(),
            arch,
            license,
            source: vec![format!("file://{}", deb_path.display())],
            sha256sums,
            depends,
            provides: vec![name.clone()],
            conflicts: vec![name.clone()],
            replaces: vec![name.clone()],
            ..PkgBuildOptions::default()
        };

        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. Runtime libraries may be missing.",
                name
            );
        }

        Ok(options.render())
    }

    /// Generate a PKGBUILD for an RPM package
    pub fn generate_rpm_pkgbuild(
        pkg_name: &str,
        pkg_info: &crate::core::models::package_info::PackageInfo,
        rpm_path: &Path,
    ) -> Result<String> {
        use crate::backends::cross::foreign_meta::{ForeignFormat, ForeignPackageMeta};

        let meta = ForeignPackageMeta::resolve(rpm_path, Some(pkg_info), ForeignFormat::Rpm);
        let name = if crate::backends::cross::foreign_meta::is_placeholder_name(pkg_name) {
            meta.name.clone()
        } else {
            pkg_name.to_string()
        };
        validate_pkgbuild_name(&name)?;
        validate_pkgbuild_version(&meta.version)?;

        let sha256sums = match &meta.sha256 {
            Some(sum) if !sum.is_empty() => vec![sum.clone()],
            _ => vec!["SKIP".to_string()],
        };
        let arch = meta
            .arch
            .clone()
            .map(|a| vec![a])
            .unwrap_or_else(|| vec!["x86_64".to_string()]);
        let license = meta
            .license
            .clone()
            .map(|l| vec![l])
            .unwrap_or_else(|| vec!["custom".to_string()]);

        let depends = crate::builder::map_foreign_deps_for_arch(
            &meta.dependencies,
            crate::builder::ForeignDepSource::Rpm,
        );

        let options = PkgBuildOptions {
            pkgname: name.clone(),
            pkgver: meta.version.clone(),
            pkgdesc: meta.pkgdesc(ForeignFormat::Rpm),
            url: meta.pkgbuild_url(),
            arch,
            license,
            source: vec![format!("file://{}", rpm_path.display())],
            sha256sums,
            depends,
            provides: vec![name.clone()],
            conflicts: vec![name.clone()],
            replaces: vec![name.clone()],
            ..PkgBuildOptions::default()
        };

        if options.depends.is_empty() {
            tracing::warn!(
                "No dependencies specified for package {}. Runtime libraries may be missing.",
                name
            );
        }

        tracing::info!(
            "PKGBUILD for {}: pkgver={}, desc={:?}, deps={}",
            options.pkgname,
            options.pkgver,
            options.pkgdesc,
            options.depends.len()
        );

        Ok(options.render())
    }

    /// Generate a PKGBUILD for a tarball
    pub fn generate_tarball_pkgbuild(
        pkg_name: &str,
        pkg_info: &crate::core::models::package_info::PackageInfo,
        tarball_path: &Path,
    ) -> Result<String> {
        validate_pkgbuild_name(pkg_name)?;
        validate_pkgbuild_version(&pkg_info.version)?;
        let options = PkgBuildOptions {
            pkgname: pkg_name.to_string(),
            pkgver: pkg_info.version.clone(),
            pkgdesc: format!("Package: {} (built from tarball)", pkg_name),
            url: pkg_info.url.clone(),
            source: vec![format!("file://{}", tarball_path.display())],
            sha256sums: vec!["SKIP".to_string()],
            ..PkgBuildOptions::default()
        };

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
    pub fn generate_from_source(pkg_name: &str, source_url: &str, version: &str) -> Result<String> {
        validate_pkgbuild_name(pkg_name)?;
        validate_pkgbuild_version(version)?;
        let options = PkgBuildOptions {
            pkgname: pkg_name.to_string(),
            pkgver: version.to_string(),
            pkgdesc: format!("Package: {} (built from source)", pkg_name),
            url: source_url.to_string(),
            source: vec![source_url.to_string()],
            sha256sums: vec!["SKIP".to_string()],
            ..PkgBuildOptions::default()
        };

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
        validate_pkgbuild_version(version)?;

        let mut options = PkgBuildOptions::default();

        // Standardize package name with distro origin and repo name prefix
        // Format: ii-{distro}-{repo_name}-{pkg_name}
        let distro_origin = get_distro_origin(&repo.repo_type);
        options.pkgname = format!("ii-{}-{}-{}", distro_origin, repo.name, pkg_name);
        options.pkgver = version.to_string();
        options.pkgdesc = format!(
            "Foreign package: {} (converted for Arch from {})",
            pkg_name, distro_origin
        );
        options.url = source_url.to_string();
        options.source = vec![format!("file://{}", pkg_path.display())];
        options.sha256sums = vec!["SKIP".to_string()];

        options.provides = vec![pkg_name.to_string()];
        options.conflicts = vec![pkg_name.to_string()];
        options.replaces = vec![pkg_name.to_string()];

        // Add package source info to pkgdesc
        options.pkgdesc = format!(
            "{} - converted from {:?} repository",
            options.pkgdesc, repo.name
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

        pkgbuild.push_str(&format!(
            "pkgname={}\n",
            shell_quote_unquoted(&self.pkgname)
        ));
        pkgbuild.push_str(&format!("pkgver={}\n", shell_quote_unquoted(&self.pkgver)));
        pkgbuild.push_str(&format!("pkgrel={}\n", self.pkgrel));
        pkgbuild.push_str(&format!("pkgdesc={}\n", shell_quote_quoted(&self.pkgdesc)));
        pkgbuild.push_str(&format!("url={}\n", shell_quote_quoted(&self.url)));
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

        if !self.replaces.is_empty() {
            pkgbuild.push_str(&format!("replaces={}\n", format_array(&self.replaces)));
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
        pkgbuild.push_str(
            "                bsdtar -xf \"$srcdir\"/$(basename \"$source\") -C \"$pkgdir\"\n",
        );
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("            *.tar.*|*.tgz)\n");
        pkgbuild.push_str("                # Extract tarball contents to pkgdir\n");
        pkgbuild.push_str(
            "                bsdtar -xf \"$srcdir\"/$(basename \"$source\") -C \"$pkgdir\"\n",
        );
        pkgbuild.push_str("                ;;\n");
        pkgbuild.push_str("        esac\n");
        pkgbuild.push_str("    done\n");
        pkgbuild.push_str("}\n");

        pkgbuild
    }
}

/// Format an array as a bash array with shell-safe element quoting
fn format_array(arr: &[String]) -> String {
    if arr.is_empty() {
        "()".to_string()
    } else {
        let quoted: Vec<String> = arr.iter().map(|s| shell_quote_unquoted(s)).collect();
        format!("({})", quoted.join(" "))
    }
}

/// Extract version from full version string
fn extract_version(full_version: &str) -> String {
    // Remove epoch and release if present
    // e.g., "1.2.3-4" -> "1.2.3"
    full_version
        .split('-')
        .next()
        .unwrap_or(full_version)
        .to_string()
}

/// Get distro origin from repo type
fn get_distro_origin(repo_type: &crate::config::RepoType) -> &'static str {
    match repo_type {
        crate::config::RepoType::Deb { .. } => "deb",
        crate::config::RepoType::Rpm { .. } => "rpm",
        crate::config::RepoType::Tarball { .. } => "tarball",
        crate::config::RepoType::Zst { .. } => "zst",
    }
}

// Dependency inference from foreign package names is intentionally unsupported.
// Accurate dependencies should come from package metadata or explicit PKGBUILD input.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::package_info::PackageInfo;
    use std::path::Path;

    fn sample_package_info(name: &str, version: &str, filename: &str, url: &str) -> PackageInfo {
        PackageInfo {
            name: name.to_string(),
            version: version.to_string(),
            filename: filename.to_string(),
            sha256: None,
            verified_key_fingerprint: None,
            url: url.to_string(),
            repo_name: "test-repo".to_string(),
            dependencies: vec!["dep1".to_string(), "dep2".to_string()],
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        }
    }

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
            replaces: vec![],
            depends: vec!["dep1".to_string(), "dep2".to_string()],
        };

        let pkgbuild = options.render();

        assert!(pkgbuild.contains("pkgname=test-package"));
        assert!(pkgbuild.contains("pkgver=1.0.0"));
        assert!(pkgbuild.contains("pkgdesc='A test package'"));
        assert!(pkgbuild.contains("depends=(dep1 dep2)"));
    }

    #[test]
    fn render_quotes_shell_metacharacters() {
        let options = PkgBuildOptions {
            pkgname: "x\"; id; \"".to_string(),
            pkgver: "1.0".to_string(),
            pkgrel: 1,
            pkgdesc: "desc\"; rm -rf /; \"".to_string(),
            arch: vec!["x86_64".to_string()],
            url: "https://evil.example/a\"; id; \"".to_string(),
            license: vec!["MIT".to_string()],
            options: vec!["!strip".to_string()],
            source: vec!["file:///tmp/x'; id; y".to_string()],
            sha256sums: vec!["SKIP".to_string()],
            provides: vec![],
            conflicts: vec![],
            replaces: vec![],
            depends: vec!["dep\"; id".to_string()],
        };

        let pkgbuild = options.render();

        // Dangerous segments must only appear inside single quotes (shell-inert)
        assert!(pkgbuild.contains("pkgname='x\"; id; \"'"));
        assert!(pkgbuild.contains("pkgdesc='desc\"; rm -rf /; \"'"));
        assert!(pkgbuild.contains("url='https://evil.example/a\"; id; \"'"));
        assert!(pkgbuild.contains("depends=('dep\"; id')"));
        // Unquoted assignment with raw metacharacters must not appear
        assert!(!pkgbuild.contains("pkgname=x\"; id"));
        assert!(!pkgbuild.contains("pkgdesc=\"desc\";"));
    }

    #[test]
    fn rejects_malicious_pkg_name_at_entrypoints() {
        let pkg_info =
            sample_package_info("evil", "1.0", "evil.deb", "https://example.com/evil.deb");
        let bad_name = "foo\"; id";
        assert!(PkgBuildGenerator::generate_deb_pkgbuild(
            bad_name,
            &pkg_info,
            Path::new("/tmp/x.deb"),
        )
        .is_err());
        assert!(PkgBuildGenerator::generate_rpm_pkgbuild(
            bad_name,
            &pkg_info,
            Path::new("/tmp/x.rpm"),
        )
        .is_err());
        assert!(PkgBuildGenerator::generate_tarball_pkgbuild(
            bad_name,
            &pkg_info,
            Path::new("/tmp/x.tar.gz"),
        )
        .is_err());
        assert!(PkgBuildGenerator::generate_from_source(
            bad_name,
            "https://example.com/src.tar.gz",
            "1.0.0",
        )
        .is_err());
    }

    #[test]
    fn rejects_malicious_version_at_entrypoints() {
        let mut pkg_info = sample_package_info(
            "safe",
            "1.0\"; rm -rf /",
            "safe.deb",
            "https://example.com/safe.deb",
        );
        assert!(PkgBuildGenerator::generate_deb_pkgbuild(
            "safe",
            &pkg_info,
            Path::new("/tmp/x.deb"),
        )
        .is_err());
        pkg_info.version = "1.0\"; rm -rf /".to_string();
        assert!(PkgBuildGenerator::generate_from_source(
            "safe",
            "https://example.com/src.tar.gz",
            "1.0\"; rm -rf /",
        )
        .is_err());
    }

    #[test]
    fn test_extract_version() {
        assert_eq!(extract_version("1.2.3-4"), "1.2.3");
        assert_eq!(extract_version("1.2.3"), "1.2.3");
        assert_eq!(extract_version("1.0.0-beta-1"), "1.0.0");
    }

    #[test]
    fn test_generate_deb_pkgbuild() {
        let pkg_info = sample_package_info(
            "test-package",
            "1.2.3-1",
            "test-package_1.2.3-1_amd64.deb",
            "https://example.com/test-package.deb",
        );

        let pkgbuild = PkgBuildGenerator::generate_deb_pkgbuild(
            "test-package",
            &pkg_info,
            Path::new("/tmp/test.deb"),
        )
        .unwrap();

        assert!(pkgbuild.contains("pkgname=test-package"));
        assert!(pkgbuild.contains("pkgver=1.2.3"));
        assert!(pkgbuild.contains("pkgdesc="));
        assert!(pkgbuild.contains("file:///tmp/test.deb"));
        assert!(pkgbuild.contains("depends=(dep1 dep2)"));
    }

    #[test]
    fn test_generate_rpm_pkgbuild() {
        let pkg_info = sample_package_info(
            "test-rpm",
            "2.0.0-5",
            "test-rpm-2.0.0-5.x86_64.rpm",
            "https://example.com/test-rpm.rpm",
        );

        let pkgbuild = PkgBuildGenerator::generate_rpm_pkgbuild(
            "test-rpm",
            &pkg_info,
            Path::new("/tmp/test.rpm"),
        )
        .unwrap();

        assert!(pkgbuild.contains("pkgname=test-rpm"));
        assert!(pkgbuild.contains("pkgver=2.0.0"));
        // Description comes from original package metadata when available.
        assert!(
            pkgbuild.contains("pkgdesc=")
                && (pkgbuild.contains("test-rpm") || pkgbuild.contains("converted from RPM"))
        );
        assert!(pkgbuild.contains("file:///tmp/test.rpm"));
        assert!(pkgbuild.contains("provides=(test-rpm)"));
        assert!(pkgbuild.contains("conflicts=(test-rpm)"));
        assert!(pkgbuild.contains("replaces=(test-rpm)"));
    }

    #[test]
    fn generate_rpm_pkgbuild_uses_repo_version_url_checksum_and_deps() {
        let dir = tempfile::tempdir().unwrap();
        let rpm = dir.path().join("MullvadVPN-2026.3_x86_64.rpm");
        std::fs::write(&rpm, b"fake-rpm").unwrap();

        let mut pkg_info = sample_package_info(
            "mullvad-vpn",
            "2026.3",
            "MullvadVPN-2026.3_x86_64.rpm",
            "https://repository.mullvad.net/rpm/stable/x86_64/MullvadVPN-2026.3_x86_64.rpm",
        );
        pkg_info.sha256 = Some("deadbeef".to_string());
        pkg_info.dependencies = vec![
            "libnotify".to_string(),
            "dbus-libs".to_string(),
            "libXScrnSaver".to_string(),
        ];

        let pkgbuild =
            PkgBuildGenerator::generate_rpm_pkgbuild("mullvad-vpn", &pkg_info, &rpm).unwrap();

        assert!(pkgbuild.contains("pkgname=mullvad-vpn"));
        assert!(pkgbuild.contains("pkgver=2026.3"));
        assert!(pkgbuild.contains("sha256sums=(deadbeef)"));
        // Foreign RPM names mapped to Arch packages (not raw Fedora names).
        assert!(pkgbuild.contains("depends=(libnotify dbus libxss)"));
        assert!(!pkgbuild.contains("dbus-libs"));
        assert!(!pkgbuild.contains("libXScrnSaver"));
        assert!(pkgbuild.contains(
            "url='https://repository.mullvad.net/rpm/stable/x86_64/MullvadVPN-2026.3_x86_64.rpm'"
        ));
        assert!(pkgbuild.contains("provides=(mullvad-vpn)"));
        assert!(pkgbuild.contains("conflicts=(mullvad-vpn)"));
        assert!(pkgbuild.contains("replaces=(mullvad-vpn)"));
    }

    #[test]
    fn test_generate_tarball_pkgbuild() {
        let pkg_info = sample_package_info(
            "test-tarball",
            "3.1.4",
            "test-tarball-3.1.4.tar.gz",
            "https://example.com/test-tarball.tar.gz",
        );

        let pkgbuild = PkgBuildGenerator::generate_tarball_pkgbuild(
            "test-tarball",
            &pkg_info,
            Path::new("/tmp/test.tar.gz"),
        )
        .unwrap();

        assert!(pkgbuild.contains("pkgname=test-tarball"));
        assert!(pkgbuild.contains("pkgver=3.1.4"));
        assert!(pkgbuild.contains("built from tarball"));
        assert!(pkgbuild.contains("file:///tmp/test.tar.gz"));
    }

    #[test]
    fn test_generate_from_source() {
        let pkgbuild = PkgBuildGenerator::generate_from_source(
            "my-package",
            "https://example.com/source.tar.gz",
            "1.0.0",
        )
        .unwrap();

        assert!(pkgbuild.contains("pkgname=my-package"));
        assert!(pkgbuild.contains("pkgver=1.0.0"));
        assert!(pkgbuild.contains("https://example.com/source.tar.gz"));
    }

    #[test]
    fn shell_quote_unquoted_safe_charset_passes_through() {
        // Characters: [a-zA-Z0-9\-_./:~+]
        assert_eq!(shell_quote_unquoted("my-package_1.0"), "my-package_1.0");
        assert_eq!(shell_quote_unquoted("x86_64"), "x86_64");
        assert_eq!(shell_quote_unquoted("/usr/bin/app"), "/usr/bin/app");
        assert_eq!(shell_quote_unquoted("pkg+extra"), "pkg+extra");
    }

    #[test]
    fn shell_quote_unquoted_empty_string_passes_through() {
        // Empty iterator satisfies all() vacuously; no quoting needed
        assert_eq!(shell_quote_unquoted(""), "");
    }

    #[test]
    fn shell_quote_unquoted_single_quote_is_escaped() {
        // Single quote is not in the safe charset, so it gets single-quoted
        // with internal single quotes escaped as '\'. Result: ''\''' (outer-quoted)
        assert_eq!(shell_quote_unquoted("'"), "''\\'''");
    }

    #[test]
    fn shell_quote_unquoted_unsafe_mid_string_gets_quoted() {
        // Safe prefix + unsafe suffix
        assert_eq!(shell_quote_unquoted("pkg;"), "'pkg;'");
        assert_eq!(shell_quote_unquoted("pkg "), "'pkg '");
        assert_eq!(shell_quote_unquoted("pkg`id`"), "'pkg`id`'");
    }

    #[test]
    fn shell_quote_quoted_always_wraps() {
        assert_eq!(shell_quote_quoted("hello"), "'hello'");
        assert_eq!(shell_quote_quoted(""), "''");
    }

    #[test]
    fn shell_quote_quoted_embedded_single_quotes_escaped() {
        assert_eq!(shell_quote_quoted("it's"), "'it'\\''s'");
        assert_eq!(shell_quote_quoted("a''b"), "'a'\\'''\\''b'");
    }
}
