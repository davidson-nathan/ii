//! Read-only validation of main configuration files.

use std::fs;
use std::path::{Path, PathBuf};

use toml::Value;

use crate::cli::output::OutputStyle;
use crate::core::cache::{parse_duration, parse_size};
use crate::infra::loading_animations::LoadingAnimation;
use crate::infra::progress::SpinnerTheme;

use super::policy::PackagePolicy;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigIssueLevel {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
    pub level: ConfigIssueLevel,
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct ConfigValidation {
    pub issues: Vec<ConfigIssue>,
}

impl ConfigValidation {
    pub fn has_errors(&self) -> bool {
        self.issues
            .iter()
            .any(|issue| issue.level == ConfigIssueLevel::Error)
    }
}

pub fn validate_main_config_root(root: &Path) -> ConfigValidation {
    let mut report = ConfigValidation::default();
    for name in ["ii.conf", "config.toml"] {
        validate_file(&root.join(name), &mut report);
    }
    report
}

fn issue(
    report: &mut ConfigValidation,
    level: ConfigIssueLevel,
    path: &Path,
    message: impl Into<String>,
) {
    report.issues.push(ConfigIssue {
        level,
        path: path.to_path_buf(),
        message: message.into(),
    });
}

fn validate_file(path: &Path, report: &mut ConfigValidation) {
    if !path.exists() {
        return;
    }
    let Ok(content) = fs::read_to_string(path) else {
        issue(report, ConfigIssueLevel::Error, path, "could not read file");
        return;
    };
    let value: Value = match toml::from_str(&content) {
        Ok(value) => value,
        Err(error) => {
            issue(
                report,
                ConfigIssueLevel::Error,
                path,
                format!("invalid TOML: {error}"),
            );
            return;
        }
    };
    let Some(table) = value.as_table() else {
        issue(
            report,
            ConfigIssueLevel::Error,
            path,
            "root must be a TOML table",
        );
        return;
    };
    for key in table.keys() {
        if !matches!(
            key.as_str(),
            "theme"
                | "output"
                | "loading_animation"
                | "dry_run"
                | "worker_user"
                | "spinner"
                | "git"
                | "policy"
                | "cache"
        ) {
            issue(
                report,
                ConfigIssueLevel::Warning,
                path,
                format!("unknown top-level key: {key}"),
            );
        }
    }
    if let Some(value) = table.get("loading_animation") {
        match value
            .as_str()
            .and_then(|value| value.parse::<LoadingAnimation>().ok())
        {
            Some(_) => (),
            None => issue(
                report,
                ConfigIssueLevel::Error,
                path,
                "loading_animation must be a valid animation name",
            ),
        }
    }
    if let Some(value) = table.get("dry_run") {
        if !value.is_bool() {
            issue(
                report,
                ConfigIssueLevel::Error,
                path,
                "dry_run must be a boolean",
            );
        }
    }
    if let Some(value) = table.get("output") {
        validate_output(value, path, report);
    }
    if let Some(value) = table.get("spinner") {
        validate_spinner(value, path, report);
    }
    if let Some(value) = table.get("policy") {
        match value
            .as_table()
            .and_then(|table| PackagePolicy::from_toml_table(table).ok())
        {
            Some(_) => (),
            None => issue(
                report,
                ConfigIssueLevel::Error,
                path,
                "policy contains an invalid value",
            ),
        }
    }
    if let Some(value) = table.get("cache") {
        validate_cache(value, path, report);
    }
}

fn validate_output(value: &Value, path: &Path, report: &mut ConfigValidation) {
    let Some(table) = value.as_table() else {
        issue(
            report,
            ConfigIssueLevel::Error,
            path,
            "[output] must be a table",
        );
        return;
    };
    for key in table.keys() {
        if key != "style" {
            issue(
                report,
                ConfigIssueLevel::Warning,
                path,
                format!("unknown [output] key: {key}"),
            );
        }
    }
    if let Some(value) = table.get("style") {
        if value
            .as_str()
            .and_then(|style| style.parse::<OutputStyle>().ok())
            .is_none()
        {
            issue(
                report,
                ConfigIssueLevel::Error,
                path,
                "output.style must be polished or compact",
            );
        }
    }
}

fn validate_spinner(value: &Value, path: &Path, report: &mut ConfigValidation) {
    let Some(table) = value.as_table() else {
        issue(
            report,
            ConfigIssueLevel::Error,
            path,
            "[spinner] must be a table",
        );
        return;
    };
    if let Some(value) = table.get("theme") {
        if value
            .as_str()
            .and_then(|theme| theme.parse::<SpinnerTheme>().ok())
            .is_none()
        {
            issue(
                report,
                ConfigIssueLevel::Error,
                path,
                "spinner.theme is invalid",
            );
        }
    }
    if let Some(value) = table.get("min_message_interval_ms") {
        if value.as_integer().filter(|value| *value >= 0).is_none() {
            issue(
                report,
                ConfigIssueLevel::Error,
                path,
                "spinner.min_message_interval_ms must be a non-negative integer",
            );
        }
    }
}

fn validate_cache(value: &Value, path: &Path, report: &mut ConfigValidation) {
    let Some(table) = value.as_table() else {
        issue(
            report,
            ConfigIssueLevel::Error,
            path,
            "[cache] must be a table",
        );
        return;
    };
    for key in ["download_ttl", "git_metadata_ttl", "repo_metadata_ttl"] {
        if let Some(value) = table.get(key) {
            if value
                .as_str()
                .and_then(|value| parse_duration(value).ok())
                .is_none()
            {
                issue(
                    report,
                    ConfigIssueLevel::Error,
                    path,
                    format!("cache.{key} must be a valid duration"),
                );
            }
        }
    }
    for key in ["auto_cleanup_threshold", "max_cache_size"] {
        if let Some(value) = table.get(key) {
            if value
                .as_str()
                .and_then(|value| parse_size(value).ok())
                .is_none()
            {
                issue(
                    report,
                    ConfigIssueLevel::Error,
                    path,
                    format!("cache.{key} must be a valid size"),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn validates_without_mutating_root() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("ii.conf"), "[output]\nstyle = 'compact'\n").unwrap();
        assert!(!validate_main_config_root(dir.path()).has_errors());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    fn warns_on_unknown_key() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("ii.conf"), "unknown = true").unwrap();
        assert!(validate_main_config_root(dir.path())
            .issues
            .iter()
            .any(|issue| issue.level == ConfigIssueLevel::Warning));
    }
    #[test]
    fn reports_invalid_values() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("ii.conf"),
            "[output]\nstyle = 4\n[cache]\ndownload_ttl = 'bad'\n",
        )
        .unwrap();
        assert!(validate_main_config_root(dir.path()).has_errors());
    }
}
