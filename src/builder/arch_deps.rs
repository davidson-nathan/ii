//! Map foreign (RPM / DEB) dependency names to Arch package names.
//!
//! Foreign package metadata uses Fedora/Debian names. Putting those raw into a
//! PKGBUILD makes `makepkg` fail with "Could not resolve all dependencies".
//! Only Arch-resolvable names belong in `depends=`. Unmapped names are dropped.

use std::collections::HashSet;

/// Source format of the foreign dependency list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForeignDepSource {
    Rpm,
    Deb,
}

/// Map foreign dependency names to Arch packages suitable for PKGBUILD `depends`.
///
/// - Drops sonames, paths, and virtual RPM markers
/// - Renames known Fedora/Debian packages to Arch equivalents
/// - Drops names that cannot be mapped (better empty than wrong)
/// - Deduplicates while preserving order
pub fn map_foreign_deps_for_arch(deps: &[String], source: ForeignDepSource) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for raw in deps {
        match map_one_foreign_dep(raw, source) {
            Some(name) => {
                if seen.insert(name.clone()) {
                    out.push(name);
                }
            }
            None => {
                tracing::debug!(
                    dep = %raw,
                    ?source,
                    "Omitting unmapped foreign dependency from Arch PKGBUILD"
                );
            }
        }
    }

    out
}

fn map_one_foreign_dep(raw: &str, source: ForeignDepSource) -> Option<String> {
    let dep = normalize_dep_token(raw)?;

    // Explicit renames first (case-insensitive for mixed-case X11 RPM names).
    if let Some(mapped) = explicit_map(&dep, source) {
        return Some(mapped);
    }

    // Drop names that clearly cannot exist as Arch packages.
    if should_drop_unmapped(&dep) {
        return None;
    }

    // Same spelling on Arch (libnotify, nss, zlib, gtk3, ...).
    Some(dep)
}

/// Strip version constraints, multiarch suffixes, and surrounding junk.
fn normalize_dep_token(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }

    // DEB alternatives: take first branch only (`a | b` already split by caller
    // in most paths; still handle inline).
    if let Some(head) = s.split('|').next() {
        s = head.trim();
    }

    // Version constraints: `foo (>= 1.0)`, `foo > 1`, `foo = 1.0-1`
    if let Some(idx) = s.find(|c: char| c == '(' || c == '<' || c == '>' || c == '=') {
        s = s[..idx].trim();
    } else if let Some(sp) = s.find(char::is_whitespace) {
        s = s[..sp].trim();
    }

    // Debian multiarch: `libfoo:amd64`
    if let Some((name, _arch)) = s.rsplit_once(':') {
        // Keep epoch-free package name; versions use `1:2.3` only in version field.
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '+') {
            s = name;
        }
    }

    let s = s.trim().trim_matches(|c| c == ',' || c == ';');
    if s.is_empty() {
        return None;
    }

    Some(s.to_string())
}

fn should_drop_unmapped(dep: &str) -> bool {
    if dep.starts_with('/') {
        return true;
    }
    if dep.contains(".so") {
        return true;
    }
    if dep.starts_with("rpmlib(") || dep.starts_with("rtld(") || dep.starts_with("config(") {
        return true;
    }
    if dep.contains('(') || dep.contains(')') {
        return true;
    }
    // Fedora/X11 style mixed case (libXScrnSaver) after explicit map failed.
    if dep.chars().any(|c| c.is_ascii_uppercase()) {
        return true;
    }
    // Common always-present base that Arch expresses differently.
    matches!(
        dep,
        "libc6"
            | "libstdc++6"
            | "libgcc-s1"
            | "libgcc1"
            | "multiarch-support"
            | "dpkg"
            | "rpm"
    )
}

fn explicit_map(dep: &str, source: ForeignDepSource) -> Option<String> {
    let lower = dep.to_ascii_lowercase();

    // Shared renames (RPM and DEB often share the Arch target).
    let shared = match lower.as_str() {
        // D-Bus
        "dbus-libs" | "libdbus-1-3" | "libdbus-1-dev" => Some("dbus"),
        // X11 / screen saver
        "libxscrnsaver" | "libxss1" | "libxss" => Some("libxss"),
        "libx11" | "libx11-6" => Some("libx11"),
        "libxext" | "libxext6" => Some("libxext"),
        "libxrandr" | "libxrandr2" => Some("libxrandr"),
        "libxi" | "libxi6" => Some("libxi"),
        "libxcursor" | "libxcursor1" => Some("libxcursor"),
        "libxdamage" | "libxdamage1" => Some("libxdamage"),
        "libxfixes" | "libxfixes3" => Some("libxfixes"),
        "libxcomposite" | "libxcomposite1" => Some("libxcomposite"),
        "libxrender" | "libxrender1" => Some("libxrender"),
        "libxtst" | "libxtst6" => Some("libxtst"),
        "libxkbcommon" | "libxkbcommon0" => Some("libxkbcommon"),
        "libxcb" | "libxcb1" => Some("libxcb"),
        // GL / graphics
        "mesa-libgl" | "libgl1" | "libgl1-mesa-glx" | "libgl" => Some("libglvnd"),
        "mesa-libegl" | "libegl1" | "libegl1-mesa" => Some("libglvnd"),
        "mesa-libgbm" | "libgbm1" => Some("mesa"),
        "libdrm" | "libdrm2" => Some("libdrm"),
        // GTK / desktop
        "libnotify" | "libnotify4" => Some("libnotify"),
        "gtk3" | "libgtk-3-0" => Some("gtk3"),
        "gtk2" | "libgtk2.0-0" => Some("gtk2"),
        "gdk-pixbuf2" | "libgdk-pixbuf-2.0-0" | "libgdk-pixbuf2.0-0" => Some("gdk-pixbuf2"),
        "glib2" | "libglib2.0-0" => Some("glib2"),
        "pango" | "libpango-1.0-0" => Some("pango"),
        "cairo" | "libcairo2" => Some("cairo"),
        "atk" | "libatk1.0-0" => Some("atk"),
        "at-spi2-atk" | "libatk-bridge2.0-0" => Some("at-spi2-core"),
        "at-spi2-core" | "libatspi2.0-0" => Some("at-spi2-core"),
        // Qt
        "qt5-qtbase" | "libqt5core5a" | "libqt5gui5" | "libqt5widgets5" => Some("qt5-base"),
        "qt5-qtwayland" => Some("qt5-wayland"),
        "qt6-qtbase" | "libqt6core6" => Some("qt6-base"),
        // Audio / media
        "alsa-lib" | "libasound2" => Some("alsa-lib"),
        "pulseaudio-libs" | "libpulse0" => Some("libpulse"),
        "pipewire-libs" => Some("pipewire"),
        // Crypto / net
        "openssl-libs" | "libssl3" | "libssl1.1" | "libssl1.0.0" => Some("openssl"),
        "nss" | "libnss3" => Some("nss"),
        "nspr" | "libnspr4" => Some("nspr"),
        "libcurl" | "libcurl4" | "libcurl3" => Some("curl"),
        "krb5-libs" | "libkrb5-3" => Some("krb5"),
        // Compression / base libs
        "zlib" | "zlib1g" => Some("zlib"),
        "xz-libs" | "liblzma5" => Some("xz"),
        "bzip2-libs" | "libbz2-1.0" => Some("bzip2"),
        "libpng" | "libpng16" | "libpng16-16" => Some("libpng"),
        "libjpeg-turbo" | "libjpeg62-turbo" | "libjpeg8" => Some("libjpeg-turbo"),
        "libwebp" | "libwebp7" | "libwebpdemux2" => Some("libwebp"),
        "freetype" | "libfreetype6" => Some("freetype2"),
        "fontconfig" | "libfontconfig1" => Some("fontconfig"),
        "harfbuzz" | "libharfbuzz0b" => Some("harfbuzz"),
        "expat" | "libexpat1" => Some("expat"),
        "sqlite-libs" | "libsqlite3-0" => Some("sqlite"),
        "libuuid" | "libuuid1" => Some("util-linux-libs"),
        "systemd-libs" | "libsystemd0" => Some("systemd-libs"),
        // C++ runtime
        "libstdc++" | "libstdc++6" => Some("gcc-libs"),
        "libgcc" | "libgcc1" | "libgcc-s1" => Some("gcc-libs"),
        "glibc" | "libc6" => Some("glibc"),
        // Wayland
        "libwayland-client" | "libwayland-client0" => Some("wayland"),
        "libwayland-server" | "libwayland-server0" => Some("wayland"),
        "libwayland-egl" | "libwayland-egl1" => Some("wayland"),
        "libwayland-cursor" | "libwayland-cursor0" => Some("wayland"),
        // Printing
        "cups-libs" | "libcups2" => Some("cups"),
        // Interpreters
        "python3" | "python39" | "python3.9" | "python3.11" | "python3.12" => Some("python"),
        "perl" | "perl-base" => Some("perl"),
        // Shell / utils often listed
        "bash" | "coreutils" | "findutils" | "grep" | "sed" | "gawk" | "which" => {
            Some(lower.as_str())
        }
        _ => None,
    };

    if let Some(pkg) = shared {
        return Some(pkg.to_string());
    }

    // RPM-only CamelCase / Fedora package names (match original casing via lower).
    if source == ForeignDepSource::Rpm {
        let rpm = match dep {
            // Preserve original mixed-case matches via lower table above;
            // extra Fedora names:
            "libXScrnSaver" => Some("libxss"),
            "libX11" => Some("libx11"),
            "libXext" => Some("libxext"),
            "libXrandr" => Some("libxrandr"),
            "libXi" => Some("libxi"),
            "libXcursor" => Some("libxcursor"),
            "libXdamage" => Some("libxdamage"),
            "libXfixes" => Some("libxfixes"),
            "libXcomposite" => Some("libxcomposite"),
            "libXrender" => Some("libxrender"),
            "libXtst" => Some("libxtst"),
            "mesa-libGL" => Some("libglvnd"),
            "mesa-libEGL" => Some("libglvnd"),
            "mesa-libgbm" => Some("mesa"),
            _ => None,
        };
        if let Some(pkg) = rpm {
            return Some(pkg.to_string());
        }
    }

    // DEB-only versioned shlib package names not covered above.
    if source == ForeignDepSource::Deb {
        // libc is always present via glibc; never list as a hard dep name that fails.
        if matches!(lower.as_str(), "libc6" | "libc6-dev") {
            return Some("glibc".to_string());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_mullvad_rpm_deps() {
        let deps = vec![
            "dbus-libs".to_string(),
            "libXScrnSaver".to_string(),
            "libnotify".to_string(),
            "libXss.so.1()(64bit)".to_string(),
            "/bin/sh".to_string(),
        ];
        let mapped = map_foreign_deps_for_arch(&deps, ForeignDepSource::Rpm);
        assert_eq!(
            mapped,
            vec![
                "dbus".to_string(),
                "libxss".to_string(),
                "libnotify".to_string(),
            ]
        );
    }

    #[test]
    fn maps_deb_shlib_deps() {
        let deps = vec![
            "libssl3".to_string(),
            "libgtk-3-0".to_string(),
            "libc6".to_string(),
            "libnotify4 (>= 0.7.0)".to_string(),
        ];
        let mapped = map_foreign_deps_for_arch(&deps, ForeignDepSource::Deb);
        assert!(mapped.contains(&"openssl".to_string()));
        assert!(mapped.contains(&"gtk3".to_string()));
        assert!(mapped.contains(&"glibc".to_string()));
        assert!(mapped.contains(&"libnotify".to_string()));
    }

    #[test]
    fn drops_unmapped_mixed_case() {
        let deps = vec!["TotallyFakeLib".to_string()];
        let mapped = map_foreign_deps_for_arch(&deps, ForeignDepSource::Rpm);
        assert!(mapped.is_empty());
    }

    #[test]
    fn dedupes_mapped_names() {
        let deps = vec![
            "dbus-libs".to_string(),
            "libdbus-1-3".to_string(),
            "dbus".to_string(),
        ];
        // dbus identity kept only once after map from dbus-libs
        let mapped = map_foreign_deps_for_arch(&deps, ForeignDepSource::Rpm);
        assert_eq!(mapped, vec!["dbus".to_string()]);
    }
}
