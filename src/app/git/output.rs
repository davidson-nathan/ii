//! Output formatter for git release installations.

use crate::app::git::types::{Architecture, AssetFormat, GitAsset, GitRelease, Libc};
use crate::cli::output::Output;
use crate::infra::progress::formatter::format_size;

/// Summary information for a git release installation.
#[derive(Debug, Clone, Default)]
pub struct GitInstallSummary {
    pub package: String,
    pub version: String,
    pub source: String,
    pub selected_asset: String,
    pub install_path: Option<String>,
    pub binary_path: Option<String>,
    pub rollback_hint: Option<String>,
}

/// Formatter for git release install/update output.
pub struct GitOutput {
    output: Output,
}

impl GitOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    /// Show release metadata.
    pub fn show_release_info(&self, release: &GitRelease, source: &str) {
        self.output
            .section_header(&format!("Git release: {} ({})", release.version, source));
        if let Some(name) = &release.name {
            self.output.key_value("Name", name);
        }
        self.output
            .key_value("Assets", release.assets.len().to_string());
        self.output.print(format!(
            "Type:   {}",
            if release.prerelease {
                "pre-release"
            } else {
                "stable"
            }
        ));
    }

    /// Show available assets and highlight the recommended asset when provided.
    pub fn show_asset_list(&self, assets: &[GitAsset], recommended_asset_name: Option<&str>) {
        self.output.section_header("Available Assets");
        for (index, asset) in assets.iter().enumerate() {
            let marker = if recommended_asset_name
                .map(|name| name == asset.name)
                .unwrap_or(false)
            {
                " (recommended)"
            } else {
                ""
            };
            self.output.print(format!(
                "{}. {}{}",
                index + 1,
                render_asset_row(asset),
                marker
            ));
        }
    }

    /// Show download progress for the selected release asset.
    pub fn show_download_progress(&self, asset_name: &str, downloaded: u64, total: u64) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output.section_header("Download");
        self.output
            .progress_line(asset_name, downloaded, total, None, None);
    }

    /// Show final summary.
    pub fn show_summary(&self, summary: &GitInstallSummary) {
        self.output.separator_with('=', 80);
        self.output.header("Summary");
        self.output.separator_with('=', 80);
        self.output.key_value(
            "Package",
            format!("{} {}", summary.package, summary.version),
        );
        self.output.key_value("Source", &summary.source);
        self.output.key_value("Asset", &summary.selected_asset);
        if let Some(path) = &summary.install_path {
            self.output.key_value("Install Path", path);
        }
        if let Some(path) = &summary.binary_path {
            self.output.key_value("Binary Path", path);
        }
        if let Some(hint) = &summary.rollback_hint {
            self.output.hint("Rollback", hint);
        }
    }
}

impl Default for GitOutput {
    fn default() -> Self {
        Self::new()
    }
}

fn render_asset_row(asset: &GitAsset) -> String {
    format!(
        "{} [{} | {} | {} | {}]",
        asset.name,
        format_name(asset.format),
        format_arch(asset.architecture.as_ref()),
        format_libc(asset.libc),
        format_size(asset.size),
    )
}

fn format_name(format: AssetFormat) -> &'static str {
    match format {
        AssetFormat::TarGz => "tar.gz",
        AssetFormat::TarXz => "tar.xz",
        AssetFormat::TarBz2 => "tar.bz2",
        AssetFormat::TarZst => "tar.zst",
        AssetFormat::Zip => "zip",
        AssetFormat::Rpm => "rpm",
        AssetFormat::Deb => "deb",
        AssetFormat::AppImage => "appimage",
        AssetFormat::Unknown => "unknown",
    }
}

fn format_arch(arch: Option<&Architecture>) -> String {
    match arch {
        Some(Architecture::X86_64) => "x86_64".to_string(),
        Some(Architecture::Aarch64) => "aarch64".to_string(),
        Some(Architecture::Armv7l) => "armv7l".to_string(),
        Some(Architecture::Armhf) => "armhf".to_string(),
        Some(Architecture::I686) => "i686".to_string(),
        Some(Architecture::Unknown(value)) => value.to_string(),
        None => "any".to_string(),
    }
}

fn format_libc(libc: Option<Libc>) -> &'static str {
    match libc {
        Some(Libc::Gnu) => "gnu",
        Some(Libc::Musl) => "musl",
        None => "any",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::git::types::OperatingSystem;

    #[test]
    fn render_asset_row_includes_detected_metadata() {
        let asset = GitAsset {
            digest: None,
            name: "tool-v1.0.0-x86_64-linux-gnu.tar.gz".to_string(),
            download_url: "https://example.com/tool-v1.0.0-x86_64-linux-gnu.tar.gz".to_string(),
            size: 10_485_760,
            format: AssetFormat::TarGz,
            architecture: Some(Architecture::X86_64),
            libc: Some(Libc::Gnu),
            operating_system: Some(OperatingSystem::Linux),
        };

        let row = render_asset_row(&asset);
        assert!(row.contains("tar.gz"));
        assert!(row.contains("x86_64"));
        assert!(row.contains("gnu"));
    }

    #[test]
    fn git_install_summary_defaults_are_empty() {
        let summary = GitInstallSummary::default();
        assert!(summary.package.is_empty());
        assert!(summary.version.is_empty());
        assert!(summary.install_path.is_none());
    }
}
