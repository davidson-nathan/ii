//! Extract package metadata from foreign (RPM/DEB) files and filenames.
//!
//! Used when converting DEB/RPM to Arch packages so PKGBUILD fields
//! (`pkgver`, `pkgdesc`, `url`, checksums, deps) reflect the original package
//! instead of placeholders like `1.0` / generic descriptions.

use std::path::Path;
use std::process::Command;

use crate::core::models::package_info::PackageInfo;

/// Metadata resolved from a foreign package for PKGBUILD generation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForeignPackageMeta {
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub arch: Option<String>,
    pub license: Option<String>,
    pub dependencies: Vec<String>,
    pub sha256: Option<String>,
    /// Original remote URL when known (repo/download).
    pub source_url: Option<String>,
}

impl ForeignPackageMeta {
    /// Merge preferred repo/caller identity with on-disk package probes.
    ///
    /// Preference order per field:
    /// 1. Non-placeholder values from `preferred` (repo metadata)
    /// 2. Values extracted from the package file / filename
    /// 3. Conservative defaults
    pub fn resolve(
        package_path: &Path,
        preferred: Option<&PackageInfo>,
        format: ForeignFormat,
    ) -> Self {
        let mut from_file = match format {
            ForeignFormat::Rpm => probe_rpm(package_path),
            ForeignFormat::Deb => probe_deb(package_path),
        };

        // Filename is a reliable fallback for name/version/arch when tools fail.
        if let Some((fname, fver, farch)) = parse_foreign_filename(
            package_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(""),
            format,
        ) {
            if is_placeholder_name(&from_file.name) {
                from_file.name = fname;
            }
            if is_placeholder_version(&from_file.version) {
                from_file.version = fver;
            }
            if from_file.arch.is_none() {
                from_file.arch = farch;
            }
        }

        let mut meta = from_file;

        if let Some(pref) = preferred {
            if !is_placeholder_name(&pref.name) {
                meta.name = pref.name.clone();
            }
            if !is_placeholder_version(&pref.version) {
                meta.version = pref.version.clone();
            }
            if meta.dependencies.is_empty() && !pref.dependencies.is_empty() {
                meta.dependencies = pref.dependencies.clone();
            }
            if meta.sha256.is_none() {
                meta.sha256 = pref.sha256.clone();
            }
            if pref.url.starts_with("http://") || pref.url.starts_with("https://") {
                meta.source_url = Some(pref.url.clone());
            }
        }

        if is_placeholder_version(&meta.version) {
            meta.version = "0.0.1".to_string();
        }
        if is_placeholder_name(&meta.name) {
            meta.name = "unknown".to_string();
        }

        // Normalize version for Arch pkgver (no epoch, no release suffix when possible).
        meta.version = normalize_pkgver(&meta.version);

        meta
    }

    /// Human-readable package description for PKGBUILD `pkgdesc`.
    pub fn pkgdesc(&self, format: ForeignFormat) -> String {
        if let Some(desc) = &self.description {
            let trimmed = desc.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        match format {
            ForeignFormat::Rpm => format!("{} (converted from RPM)", self.name),
            ForeignFormat::Deb => format!("{} (converted from DEB)", self.name),
        }
    }

    /// URL field for PKGBUILD: homepage, else remote source, else empty.
    pub fn pkgbuild_url(&self) -> String {
        if let Some(home) = &self.homepage {
            let t = home.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
        if let Some(src) = &self.source_url {
            let t = src.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
        String::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForeignFormat {
    Rpm,
    Deb,
}

pub fn is_placeholder_name(name: &str) -> bool {
    let n = name.trim();
    n.is_empty() || n.eq_ignore_ascii_case("unknown")
}

pub fn is_placeholder_version(version: &str) -> bool {
    let v = version.trim();
    v.is_empty()
        || v.eq_ignore_ascii_case("pending")
        || v.eq_ignore_ascii_case("unknown")
        || v == "0"
}

/// Convert upstream version to something makepkg accepts as `pkgver`.
///
/// - Strips epoch (`2:1.0` → `1.0`)
/// - Replaces hyphens with underscores (Arch pkgver cannot contain `-`)
pub fn normalize_pkgver(version: &str) -> String {
    let mut v = version.trim().to_string();
    if let Some((epoch, rest)) = v.split_once(':') {
        if epoch.chars().all(|c| c.is_ascii_digit()) {
            v = rest.to_string();
        }
    }
    // Drop trailing RPM release if present as separate -N only when entire
    // trailing segment is purely numeric (1.2.3-4 → keep 1.2.3 for pkgver via
    // extract; but 2026.3 has no release). For Arch we map `-` → `_`.
    v.replace('-', "_")
}

/// Parse NEVRA-like foreign package filenames.
///
/// Supported shapes:
/// - `name-version-release.arch.rpm`
/// - `name-version_arch.rpm` (Mullvad-style)
/// - `name_version_arch.deb`
/// - `name-version.arch.rpm`
pub fn parse_foreign_filename(
    filename: &str,
    format: ForeignFormat,
) -> Option<(String, String, Option<String>)> {
    let lower = filename.to_ascii_lowercase();
    let stem = match format {
        ForeignFormat::Rpm => lower.strip_suffix(".rpm")?,
        ForeignFormat::Deb => lower
            .strip_suffix(".deb")
            .or_else(|| lower.strip_suffix(".udeb"))?,
    };
    // Keep original stem casing from filename for name/version tokens.
    let stem_orig = match format {
        ForeignFormat::Rpm => filename
            .strip_suffix(".rpm")
            .or_else(|| filename.strip_suffix(".RPM"))?,
        ForeignFormat::Deb => filename
            .strip_suffix(".deb")
            .or_else(|| filename.strip_suffix(".DEB"))
            .or_else(|| filename.strip_suffix(".udeb"))?,
    };

    const ARCHES: &[&str] = &[
        "x86_64", "amd64", "aarch64", "arm64", "i686", "i386", "armv7hl", "armhf", "noarch", "all",
        "any",
    ];

    for arch in ARCHES {
        // name-version_arch or name_version_arch (underscore before arch)
        let usuffix = format!("_{}", arch);
        if let Some(rest) = strip_suffix_ci(stem_orig, &usuffix) {
            if let Some((name, ver)) = split_name_and_version(rest) {
                return Some((name, ver, Some((*arch).to_string())));
            }
            // Deb-style: name_version (last underscore separates version)
            if let Some((name, ver)) = split_underscore_name_version(rest) {
                return Some((name, ver, Some((*arch).to_string())));
            }
        }
        // name-version-release.arch or name-version.arch
        let dsuffix = format!(".{}", arch);
        if let Some(rest) = strip_suffix_ci(stem_orig, &dsuffix) {
            if let Some((name, ver)) = split_name_and_version(rest) {
                return Some((name, ver, Some((*arch).to_string())));
            }
        }
    }

    // No arch: try name-version still
    if let Some((name, ver)) = split_name_and_version(stem_orig) {
        return Some((name, ver, None));
    }

    // Deb: name_version_arch already handled; try name_version
    if matches!(format, ForeignFormat::Deb) {
        if let Some((name, rest)) = stem_orig.split_once('_') {
            if !name.is_empty() {
                if let Some((ver, _arch)) = rest.rsplit_once('_') {
                    if version_looks_valid(ver) {
                        return Some((name.to_string(), ver.to_string(), None));
                    }
                } else if version_looks_valid(rest) {
                    return Some((name.to_string(), rest.to_string(), None));
                }
            }
        }
    }

    let _ = stem; // silence unused when strip used stem_orig
    None
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    if s.len() >= suffix.len() && s[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix) {
        Some(&s[..s.len() - suffix.len()])
    } else {
        None
    }
}

/// Split `name-1.2.3` or `name-1.2.3-1` into (name, version[+release joined]).
fn split_name_and_version(s: &str) -> Option<(String, String)> {
    // Deb uses underscores: handled by split_underscore_name_version.
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() < 2 {
        return split_underscore_name_version(s);
    }

    let mut name_parts = Vec::new();
    let mut ver_idx = None;
    for (i, part) in parts.iter().enumerate() {
        if part.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            ver_idx = Some(i);
            break;
        }
        name_parts.push(*part);
    }
    let ver_idx = ver_idx?;
    if name_parts.is_empty() {
        return None;
    }
    let version = parts[ver_idx..].join("-");
    if !version_looks_valid(&version) {
        return None;
    }
    Some((name_parts.join("-"), version))
}

/// Split `name_version` or `name_with_dashes_version` on the last underscore
/// where the right side looks like a version.
fn split_underscore_name_version(s: &str) -> Option<(String, String)> {
    let idx = s.rfind('_')?;
    let (name, ver) = s.split_at(idx);
    let ver = &ver[1..];
    if name.is_empty() || !version_looks_valid(ver) {
        return None;
    }
    Some((name.to_string(), ver.to_string()))
}

fn version_looks_valid(v: &str) -> bool {
    let v = v.trim();
    if v.is_empty() {
        return false;
    }
    // Must start with a digit (Arch/RPM common) or be dotted numeric-ish.
    v.chars().next().is_some_and(|c| c.is_ascii_digit())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '~' | '-'))
}

fn probe_rpm(path: &Path) -> ForeignPackageMeta {
    let mut meta = ForeignPackageMeta::default();

    // Queryformat: name, version, summary, url, arch, license (NUL-separated)
    if let Some(output) = run_rpm_query(
        path,
        "%{NAME}\\n%{VERSION}\\n%{SUMMARY}\\n%{URL}\\n%{ARCH}\\n%{LICENSE}\\n",
    ) {
        let mut lines = output.lines();
        if let Some(name) = lines.next() {
            if !name.is_empty() && name != "(none)" {
                meta.name = name.trim().to_string();
            }
        }
        if let Some(ver) = lines.next() {
            if !ver.is_empty() && ver != "(none)" {
                meta.version = ver.trim().to_string();
            }
        }
        if let Some(summary) = lines.next() {
            let s = summary.trim();
            if !s.is_empty() && s != "(none)" {
                meta.description = Some(s.to_string());
            }
        }
        if let Some(url) = lines.next() {
            let u = url.trim();
            if !u.is_empty() && u != "(none)" {
                meta.homepage = Some(u.to_string());
            }
        }
        if let Some(arch) = lines.next() {
            let a = arch.trim();
            if !a.is_empty() && a != "(none)" {
                meta.arch = Some(map_arch_to_pacman(a));
            }
        }
        if let Some(license) = lines.next() {
            let l = license.trim();
            if !l.is_empty() && l != "(none)" {
                meta.license = Some(l.to_string());
            }
        }
    }

    if meta.dependencies.is_empty() {
        if let Some(deps) = run_rpm_query(path, "[%{REQUIRENAME}\\n]") {
            meta.dependencies = deps
                .lines()
                .map(str::trim)
                .filter(|d| !d.is_empty())
                .filter(|d| !d.starts_with("rpmlib("))
                .filter(|d| !d.starts_with("rtld("))
                .filter(|d| !d.starts_with("config("))
                .filter(|d| !d.starts_with('/'))
                .filter(|d| !d.contains(".so"))
                .filter(|d| *d != "rpmlib")
                .map(ToOwned::to_owned)
                .collect();
        }
    }

    // Desktop file description/homepage when rpm query failed
    if meta.description.is_none() || meta.homepage.is_none() {
        enrich_from_desktop(path, &mut meta);
    }

    meta
}

fn probe_deb(path: &Path) -> ForeignPackageMeta {
    let mut meta = ForeignPackageMeta::default();

    if let Some(control) = read_deb_control(path) {
        for line in control.lines() {
            if let Some(v) = line.strip_prefix("Package: ") {
                meta.name = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Version: ") {
                // Debian version may be "1:2.3-4" → keep for normalize later
                meta.version = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Description: ") {
                meta.description = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Homepage: ") {
                meta.homepage = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("Architecture: ") {
                meta.arch = Some(map_arch_to_pacman(v.trim()));
            } else if let Some(v) = line.strip_prefix("Depends: ") {
                meta.dependencies = parse_deb_depends(v);
            }
        }
    }

    if meta.description.is_none() || meta.homepage.is_none() {
        enrich_from_desktop(path, &mut meta);
    }

    meta
}

fn run_rpm_query(path: &Path, queryformat: &str) -> Option<String> {
    let output = Command::new("rpm")
        .args(["-qp", "--queryformat", queryformat])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

fn read_deb_control(path: &Path) -> Option<String> {
    // Prefer dpkg-deb
    if let Ok(output) = Command::new("dpkg-deb")
        .args([
            "-f",
            path.to_str()?,
            "Package",
            "Version",
            "Description",
            "Homepage",
            "Architecture",
            "Depends",
        ])
        .output()
    {
        if output.status.success() {
            // -f with multiple fields is not always multi-line; fall back to -I
        }
    }

    if let Ok(output) = Command::new("dpkg-deb")
        .args(["-I", path.to_str()?])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            // dpkg-deb -I prefixes lines with " " in control section
            return Some(extract_control_fields_from_dpkg_i(&text));
        }
    }

    // bsdtar: control.tar.* inside deb
    let list = Command::new("bsdtar")
        .args(["-tf", path.to_str()?])
        .output()
        .ok()?;
    if !list.status.success() {
        return None;
    }
    let listing = String::from_utf8_lossy(&list.stdout);
    let control_member = listing.lines().find(|l| {
        let b = l.trim_start_matches("./");
        b.starts_with("control.tar")
    })?;
    let tar_out = Command::new("bsdtar")
        .args(["-xOf", path.to_str()?, control_member.trim()])
        .output()
        .ok()?;
    if !tar_out.status.success() {
        return None;
    }
    // Nested: extract control file from control archive bytes via bsdtar -f -
    // Simpler path: many debs allow `bsdtar -xOf deb.deb control` not available.
    // Use ar + bsdtar when needed, skip if empty.
    let _ = tar_out;
    None
}

fn extract_control_fields_from_dpkg_i(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with("Package: ")
            || line.starts_with("Version: ")
            || line.starts_with("Description: ")
            || line.starts_with("Homepage: ")
            || line.starts_with("Architecture: ")
            || line.starts_with("Depends: ")
        {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn parse_deb_depends(depends: &str) -> Vec<String> {
    depends
        .split(',')
        .map(|d| {
            // Strip version constraints: `libc6 (>= 2.14)` → `libc6`
            d.split_whitespace()
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches('|')
                .to_string()
        })
        .filter(|d| !d.is_empty())
        .collect()
}

fn map_arch_to_pacman(arch: &str) -> String {
    match arch {
        "amd64" | "x86_64" => "x86_64".to_string(),
        "arm64" | "aarch64" => "aarch64".to_string(),
        "i386" | "i686" => "i686".to_string(),
        "all" | "any" | "noarch" => "any".to_string(),
        other => other.to_string(),
    }
}

/// Pull Name=/Comment=/URL= from the first `.desktop` file inside the package.
fn enrich_from_desktop(path: &Path, meta: &mut ForeignPackageMeta) {
    let path_str = match path.to_str() {
        Some(s) => s,
        None => return,
    };
    let list = match Command::new("bsdtar").args(["-tf", path_str]).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => return,
    };
    let desktop = list.lines().find(|l| {
        let l = l.trim_start_matches("./");
        l.ends_with(".desktop") && l.contains("applications")
    });
    let Some(member) = desktop else {
        return;
    };
    let content = match Command::new("bsdtar")
        .args(["-xOf", path_str, member.trim()])
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => return,
    };

    let mut name = None;
    let mut comment = None;
    for line in content.lines() {
        if let Some(v) = line.strip_prefix("Name=") {
            if name.is_none() {
                name = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("Comment=") {
            if comment.is_none() {
                comment = Some(v.trim().to_string());
            }
        }
    }
    if meta.description.is_none() {
        meta.description = comment.or(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mullvad_rpm_filename() {
        let (n, v, a) =
            parse_foreign_filename("MullvadVPN-2026.3_x86_64.rpm", ForeignFormat::Rpm).unwrap();
        assert_eq!(n, "MullvadVPN");
        assert_eq!(v, "2026.3");
        assert_eq!(a.as_deref(), Some("x86_64"));
    }

    #[test]
    fn parse_classic_rpm_filename() {
        let (n, v, a) =
            parse_foreign_filename("vim-8.2.1234-1.x86_64.rpm", ForeignFormat::Rpm).unwrap();
        assert_eq!(n, "vim");
        assert_eq!(v, "8.2.1234-1");
        assert_eq!(a.as_deref(), Some("x86_64"));
    }

    #[test]
    fn parse_deb_filename() {
        let (n, v, a) =
            parse_foreign_filename("mullvad-vpn_2025.7_amd64.deb", ForeignFormat::Deb).unwrap();
        assert_eq!(n, "mullvad-vpn");
        assert_eq!(v, "2025.7");
        assert_eq!(a.as_deref(), Some("amd64"));
    }

    #[test]
    fn normalize_pkgver_strips_epoch_and_hyphens() {
        assert_eq!(normalize_pkgver("2:1.2.3-4"), "1.2.3_4");
        assert_eq!(normalize_pkgver("2026.3"), "2026.3");
    }

    #[test]
    fn placeholder_detection() {
        assert!(is_placeholder_version("pending"));
        assert!(is_placeholder_version(""));
        assert!(!is_placeholder_version("1.0"));
        assert!(!is_placeholder_version("2026.3"));
        assert!(is_placeholder_name("unknown"));
        assert!(!is_placeholder_name("mullvad-vpn"));
    }

    #[test]
    fn resolve_prefers_repo_package_info() {
        let dir = tempfile::tempdir().unwrap();
        // Nonexistent path: file probes empty, filename parse still works via preferred filename
        let rpm = dir.path().join("MullvadVPN-2026.3_x86_64.rpm");
        std::fs::write(&rpm, b"not-a-real-rpm").unwrap();

        let preferred = PackageInfo {
            name: "mullvad-vpn".to_string(),
            version: "2026.3".to_string(),
            filename: "MullvadVPN-2026.3_x86_64.rpm".to_string(),
            sha256: Some("abc".to_string()),
            verified_key_fingerprint: None,
            url: "https://repository.mullvad.net/rpm/stable/x86_64/MullvadVPN-2026.3_x86_64.rpm"
                .to_string(),
            repo_name: "mullvad".to_string(),
            dependencies: vec!["libnotify".to_string()],
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let meta = ForeignPackageMeta::resolve(&rpm, Some(&preferred), ForeignFormat::Rpm);
        assert_eq!(meta.name, "mullvad-vpn");
        assert_eq!(meta.version, "2026.3");
        assert_eq!(meta.sha256.as_deref(), Some("abc"));
        assert_eq!(
            meta.source_url.as_deref(),
            Some("https://repository.mullvad.net/rpm/stable/x86_64/MullvadVPN-2026.3_x86_64.rpm")
        );
        assert!(meta.dependencies.contains(&"libnotify".to_string()));
        assert_eq!(
            meta.pkgbuild_url(),
            "https://repository.mullvad.net/rpm/stable/x86_64/MullvadVPN-2026.3_x86_64.rpm"
        );
    }

    #[test]
    fn resolve_from_filename_when_no_preferred() {
        let dir = tempfile::tempdir().unwrap();
        let rpm = dir.path().join("MullvadVPN-2026.3_x86_64.rpm");
        std::fs::write(&rpm, b"not-a-real-rpm").unwrap();

        let meta = ForeignPackageMeta::resolve(&rpm, None, ForeignFormat::Rpm);
        assert_eq!(meta.name, "MullvadVPN");
        assert_eq!(meta.version, "2026.3");
        assert_eq!(meta.arch.as_deref(), Some("x86_64"));
    }
}
