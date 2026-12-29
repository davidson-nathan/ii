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
                CompletionShell::Fish => format!("set -gx PATH {} $PATH\n", fish_quote(&path)),
                CompletionShell::Tlsh => format!(
                    "env PATH = {} + \":\" + $env.PATH\n",
                    serde_json::to_string(&path).unwrap_or_default()
                ),
            }
        })
        .collect()
}

/// Directories containing launchers installed by ii outside language slots.
pub fn launcher_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(home) = dirs::home_dir() {
        paths.push(home.join(".local/bin"));
    }
    if let Some(bin) = dirs::executable_dir() {
        if !paths.contains(&bin) {
            paths.push(bin);
        }
    }
    paths.push(PathBuf::from("/usr/local/bin"));
    paths
}

/// Add launcher directories only when absent, preserving existing PATH order.
pub fn launcher_shell_init(shell: CompletionShell, paths: &[PathBuf]) -> String {
    paths
        .iter()
        .rev()
        .map(|path| {
            let path = path.to_string_lossy();
            match shell {
                CompletionShell::Bash | CompletionShell::Zsh => {
                    let quoted = quote(&path);
                    format!("case \":$PATH:\" in *:{quoted}:*) ;; *) export PATH={quoted}:\"$PATH\" ;; esac\n")
                }
                CompletionShell::Fish => {
                    let quoted = fish_quote(&path);
                    format!("contains -- {quoted} $PATH; or set -gx PATH {quoted} $PATH\n")
                }
                CompletionShell::Tlsh => {
                    let quoted = serde_json::to_string(&path).unwrap_or_default();
                    format!("env PATH = {quoted} + \":\" + $env.PATH\n")
                }
            }
        })
        .collect()
}

fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn fish_quote(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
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
            CompletionShell::Fish => format!("set -gx {key} {}\n", fish_quote(value)),
            CompletionShell::Tlsh => format!(
                "env {key} = {}\n",
                serde_json::to_string(value).unwrap_or_default()
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn launcher_paths_are_quoted_and_added_once() {
        let path = PathBuf::from("/tmp/ii a 'b\\c/bin");
        for (shell, program, print_path) in [
            (CompletionShell::Bash, "bash", "printf '%s' \"$PATH\""),
            (CompletionShell::Zsh, "zsh", "printf '%s' \"$PATH\""),
            (CompletionShell::Fish, "fish", "string join : $PATH"),
        ] {
            let init = launcher_shell_init(shell, std::slice::from_ref(&path));
            let script = format!("{init}{init}{print_path}");
            let output = match Command::new(program)
                .args(["-c", &script])
                .env("PATH", "/usr/bin:/bin")
                .output()
            {
                Ok(output) => output,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => panic!("{program}: {err}"),
            };
            assert!(output.status.success(), "{program}: {:?}", output.stderr);
            let result = String::from_utf8(output.stdout).unwrap();
            let entries = result.trim().split(':').collect::<Vec<_>>();
            assert_eq!(
                entries
                    .iter()
                    .filter(|entry| **entry == path.to_str().unwrap())
                    .count(),
                1
            );
            assert!(entries.contains(&"/usr/bin"));
        }
    }
}
