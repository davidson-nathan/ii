use crate::cli::CompletionShell;
use crate::config::{Config, ConfigMode};
use std::path::PathBuf;

pub fn root(config: &Config) -> PathBuf {
    config
        .db_path
        .parent()
        .unwrap_or(&config.root_dir)
        .join("languages")
}

pub fn system_root(config: &Config) -> bool {
    config.mode == ConfigMode::System
}

pub fn shell_init(shell: CompletionShell, paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| {
            let path = path.to_string_lossy();
            match shell {
                CompletionShell::Bash | CompletionShell::Zsh => {
                    format!("export PATH={}:\"$PATH\"\n", quote(&path))
                }
                CompletionShell::Fish => format!("set -gx PATH {} $PATH\n", quote(&path)),
                CompletionShell::Tlsh => format!(
                    "env PATH = {} + \":\" + $env.PATH\n",
                    serde_json::to_string(&path).unwrap_or_default()
                ),
            }
        })
        .collect()
}

fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Environment needed by the selected runtime, expressed through its stable current link.
pub fn variables(config: &Config, language: &str) -> Vec<(String, String)> {
    let current = root(config).join(language).join("current");
    let values: Vec<(&str, PathBuf)> = match language {
        "java" => vec![("JAVA_HOME", current)],
        "dotnet" | "csharp" => vec![("DOTNET_ROOT", current)],
        "rust" => vec![
            ("RUSTUP_HOME", current.join("rustup")),
            ("CARGO_HOME", current.join("cargo")),
        ],
        _ => vec![],
    };
    values
        .into_iter()
        .map(|(key, value)| (key.into(), value.to_string_lossy().into_owned()))
        .collect()
}

pub fn shell_variables(shell: CompletionShell, values: &[(String, String)]) -> String {
    values
        .iter()
        .map(|(key, value)| match shell {
            CompletionShell::Bash | CompletionShell::Zsh => {
                format!("export {key}={}\n", quote(value))
            }
            CompletionShell::Fish => format!("set -gx {key} {}\n", quote(value)),
            CompletionShell::Tlsh => format!(
                "env {key} = {}\n",
                serde_json::to_string(value).unwrap_or_default()
            ),
        })
        .collect()
}
