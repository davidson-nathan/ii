use std::collections::HashMap;

use crate::app::tar_install::{TarInstallError, TarInstallResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolMetadata {
    pub name: &'static str,
    pub download_template: &'static str,
    pub checksum_template: &'static str,
    pub versions_url: &'static str,
}

#[derive(Debug, Clone, Default)]
pub struct ToolRegistry {
    tools: HashMap<&'static str, ToolMetadata>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        let mut tools = HashMap::new();
        tools.insert(
            "go",
            ToolMetadata {
                name: "go",
                download_template: "https://go.dev/dl/go{version}.linux-{arch}.tar.gz",
                checksum_template: "https://go.dev/dl/go{version}.linux-{arch}.tar.gz.sha256",
                versions_url: "https://go.dev/dl/?mode=json",
            },
        );
        tools.insert(
            "nodejs",
            ToolMetadata {
                name: "nodejs",
                download_template:
                    "https://nodejs.org/dist/v{version}/node-v{version}-linux-{arch}.tar.xz",
                checksum_template: "https://nodejs.org/dist/v{version}/SHASUMS256.txt",
                versions_url: "https://nodejs.org/dist/index.json",
            },
        );
        tools.insert(
            "rust",
            ToolMetadata {
                name: "rust",
                download_template:
                    "https://static.rust-lang.org/dist/rust-{version}-{arch}-unknown-linux-gnu.tar.xz",
                checksum_template:
                    "https://static.rust-lang.org/dist/rust-{version}-{arch}-unknown-linux-gnu.tar.xz.sha256",
                versions_url: "https://static.rust-lang.org/dist/channel-rust-stable.toml",
            },
        );
        tools.insert(
            "python",
            ToolMetadata {
                name: "python",
                download_template:
                    "https://www.python.org/ftp/python/{version}/Python-{version}.tgz",
                checksum_template:
                    "https://www.python.org/ftp/python/{version}/Python-{version}.tgz.asc",
                versions_url: "https://www.python.org/ftp/python/",
            },
        );
        Self { tools }
    }

    pub fn metadata(&self, tool: &str) -> Option<&ToolMetadata> {
        let normalized = normalize_tool_name(tool);
        self.tools.get(normalized.as_str())
    }

    pub fn get_download_url(
        &self,
        tool: &str,
        version: &str,
        arch: &str,
    ) -> TarInstallResult<String> {
        let metadata = self.metadata(tool).ok_or_else(|| {
            TarInstallError::InvalidMetadata(format!("unknown tar tool '{}'", tool))
        })?;
        Ok(fill_template(metadata.download_template, version, arch))
    }

    pub fn get_checksum_url(
        &self,
        tool: &str,
        version: &str,
        arch: &str,
    ) -> TarInstallResult<String> {
        let metadata = self.metadata(tool).ok_or_else(|| {
            TarInstallError::InvalidMetadata(format!("unknown tar tool '{}'", tool))
        })?;
        Ok(fill_template(metadata.checksum_template, version, arch))
    }
}

fn normalize_tool_name(value: &str) -> String {
    let lower = value.trim().to_ascii_lowercase();
    match lower.as_str() {
        "node" => "nodejs".to_string(),
        other => other.to_string(),
    }
}

fn fill_template(template: &str, version: &str, arch: &str) -> String {
    template
        .replace("{version}", version)
        .replace("{arch}", arch)
}

#[cfg(test)]
mod tests {
    use super::ToolRegistry;

    #[test]
    fn go_download_url_is_rendered() {
        let registry = ToolRegistry::new();
        let url = registry.get_download_url("go", "1.22.5", "amd64").unwrap();
        assert_eq!(url, "https://go.dev/dl/go1.22.5.linux-amd64.tar.gz");
    }

    #[test]
    fn node_alias_resolves_to_nodejs() {
        let registry = ToolRegistry::new();
        let url = registry.get_download_url("node", "22.0.0", "x64").unwrap();
        assert!(url.contains("node-v22.0.0-linux-x64.tar.xz"));
    }
}
