//! Persistent configuration inspection and mutation.

use std::fs;
use std::path::PathBuf;

use crate::cli::output::Output;
use crate::cli::ConfigAction;
use crate::config::validation::{validate_main_config_root, ConfigIssueLevel};
use crate::config::{Config, ConfigMode};
use crate::core::errors::{IiError, Result};

/// Allowlisted configuration keys exposed through `ii config`.
const ALLOWED_KEYS: &[&str] = &[
    "theme",
    "output.style",
    "loading_animation",
    "dry_run",
    "cache.directory",
    "cache.auto_cleanup",
    "cache.auto_cleanup_threshold",
    "worker_user",
];

/// Dispatch configuration subcommands.
pub fn cmd_config(config: &Config, action: ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Get { key } => config_get(config, &key),
        ConfigAction::Set { key, value } => config_set(config, &key, &value),
        ConfigAction::Edit => config_edit(config),
        ConfigAction::Check => config_check(config),
        ConfigAction::Show => config_show(config),
    }
}

fn ensure_allowed(key: &str) -> Result<()> {
    if ALLOWED_KEYS.contains(&key) {
        Ok(())
    } else {
        Err(IiError::ValidationError(format!(
            "Unknown configuration key '{}'. Allowed keys: {}",
            key,
            ALLOWED_KEYS.join(", ")
        )))
    }
}

fn config_get(config: &Config, key: &str) -> Result<()> {
    ensure_allowed(key)?;
    let out = Output::new();
    let value = read_key(config, key)?;
    out.print(value);
    Ok(())
}

fn config_set(config: &Config, key: &str, value: &str) -> Result<()> {
    ensure_allowed(key)?;
    validate_value(key, value)?;
    let path = primary_config_path(config)?;
    let mut table = load_toml_table(&path)?;
    set_key_in_table(&mut table, key, value)?;
    let content = toml::to_string_pretty(&toml::Value::Table(table))
        .map_err(|e| IiError::ConfigSaveError(e.to_string()))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(IiError::IoError)?;
    }
    fs::write(&path, content).map_err(IiError::IoError)?;
    let out = Output::new();
    out.success(format!("Set {} = {}", key, redact_if_secret(key, value)));
    Ok(())
}

fn config_edit(config: &Config) -> Result<()> {
    let path = primary_config_path(config)?;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(IiError::IoError)?;
        }
        fs::write(&path, "# ii configuration\n").map_err(IiError::IoError)?;
    }
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
    let status = std::process::Command::new(&editor)
        .arg(&path)
        .status()
        .map_err(|e| IiError::CommandFailed(format!("Failed to open editor: {}", e)))?;
    let out = Output::new();
    if status.success() {
        out.success(format!("Edited {}", path.display()));
    } else {
        return Err(IiError::ProgramFailed {
            program: editor,
            status: status.to_string(),
        });
    }
    Ok(())
}

fn config_check(config: &Config) -> Result<()> {
    let report = validate_main_config_root(&config.root_dir);
    let out = Output::new();
    for issue in &report.issues {
        match issue.level {
            ConfigIssueLevel::Warning => {
                out.warning(format!("{}: {}", issue.path.display(), issue.message));
            }
            ConfigIssueLevel::Error => {
                out.error(format!("{}: {}", issue.path.display(), issue.message));
            }
        }
    }
    if report.has_errors() {
        return Err(IiError::ConfigParseError(
            "configuration check failed".to_string(),
        ));
    }
    out.success("Configuration check passed.");
    Ok(())
}

fn config_show(config: &Config) -> Result<()> {
    let out = Output::new();
    out.header("Effective configuration");
    out.key_value("Mode", format!("{:?}", config.mode));
    out.key_value("Root", config.root_dir.display().to_string());
    out.blank();
    for key in ALLOWED_KEYS {
        let value = read_key(config, key)?;
        let source = key_source(config, key);
        if out.style() == crate::cli::output::OutputStyle::Polished {
            out.key_value(
                key,
                format!(
                    "{}  {}",
                    redact_if_secret(key, &value),
                    out.muted(&format!("[{source}]"))
                ),
            );
            continue;
        }
        out.print(format!(
            "{} = {}  [{}]",
            key,
            redact_if_secret(key, &value),
            source
        ));
    }
    out.blank();
    out.print("Sources: file (config file), default (built-in), cli (this invocation).");
    out.print("Secret values are redacted.");
    Ok(())
}

fn read_key(config: &Config, key: &str) -> Result<String> {
    let value = match key {
        "theme" => config.theme().to_string(),
        "output.style" => config.output_style().as_str().to_string(),
        "loading_animation" => config.loading_animation().to_string(),
        "dry_run" => config.dry_run().to_string(),
        "cache.directory" => config
            .cache
            .directory
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| config.cache_dir.display().to_string()),
        "cache.auto_cleanup" => config.cache.auto_cleanup.to_string(),
        "cache.auto_cleanup_threshold" => config.cache.auto_cleanup_threshold.to_string(),
        "worker_user" => config.worker_user.clone(),
        _ => {
            return Err(IiError::ValidationError(format!(
                "Unknown configuration key '{}'",
                key
            )))
        }
    };
    Ok(value)
}

fn validate_value(key: &str, value: &str) -> Result<()> {
    match key {
        "theme" => {
            value
                .parse::<crate::cli::theme::ThemeName>()
                .map_err(IiError::ConfigParseError)?;
        }
        "output.style" => {
            value
                .parse::<crate::cli::output::OutputStyle>()
                .map_err(IiError::ConfigParseError)?;
        }
        "loading_animation" => {
            value
                .parse::<crate::infra::loading_animations::LoadingAnimation>()
                .map_err(|_| {
                    IiError::ConfigParseError(format!("Invalid loading_animation '{}'", value))
                })?;
        }
        "dry_run" | "cache.auto_cleanup" => {
            parse_bool(value)?;
        }
        "cache.auto_cleanup_threshold" => {
            crate::core::cache::parse_size(value)?;
        }
        "cache.directory" | "worker_user" if value.trim().is_empty() => {
            return Err(IiError::ValidationError(format!(
                "{} must not be empty",
                key
            )));
        }
        "cache.directory" | "worker_user" => {}
        _ => {}
    }
    Ok(())
}

fn parse_bool(value: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(IiError::ValidationError(format!(
            "Invalid boolean value '{}'",
            value
        ))),
    }
}

fn primary_config_path(config: &Config) -> Result<PathBuf> {
    let conf = config.root_dir.join("ii.conf");
    let toml = config.root_dir.join("config.toml");
    if conf.exists() {
        Ok(conf)
    } else if toml.exists() {
        Ok(toml)
    } else {
        Ok(conf)
    }
}

fn load_toml_table(path: &PathBuf) -> Result<toml::map::Map<String, toml::Value>> {
    if !path.exists() {
        return Ok(toml::map::Map::new());
    }
    let content = fs::read_to_string(path).map_err(IiError::IoError)?;
    let value: toml::Value =
        toml::from_str(&content).map_err(|e| IiError::ConfigParseError(e.to_string()))?;
    match value {
        toml::Value::Table(table) => Ok(table),
        _ => Err(IiError::ConfigParseError(
            "configuration root must be a table".to_string(),
        )),
    }
}

fn set_key_in_table(
    table: &mut toml::map::Map<String, toml::Value>,
    key: &str,
    value: &str,
) -> Result<()> {
    match key {
        "theme" => {
            table.insert("theme".to_string(), toml::Value::String(value.to_string()));
        }
        "output.style" => {
            let output = table
                .entry("output".to_string())
                .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
            let output_table = output
                .as_table_mut()
                .ok_or_else(|| IiError::ConfigParseError("[output] must be a table".to_string()))?;
            output_table.insert("style".to_string(), toml::Value::String(value.to_string()));
        }
        "loading_animation" => {
            table.insert(
                "loading_animation".to_string(),
                toml::Value::String(value.to_string()),
            );
        }
        "dry_run" => {
            table.insert(
                "dry_run".to_string(),
                toml::Value::Boolean(parse_bool(value)?),
            );
        }
        "cache.directory" => {
            let cache = table
                .entry("cache".to_string())
                .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
            let cache_table = cache
                .as_table_mut()
                .ok_or_else(|| IiError::ConfigParseError("[cache] must be a table".to_string()))?;
            cache_table.insert(
                "directory".to_string(),
                toml::Value::String(value.to_string()),
            );
        }
        "cache.auto_cleanup" => {
            let cache = table
                .entry("cache".to_string())
                .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
            let cache_table = cache
                .as_table_mut()
                .ok_or_else(|| IiError::ConfigParseError("[cache] must be a table".to_string()))?;
            cache_table.insert(
                "auto_cleanup".to_string(),
                toml::Value::Boolean(parse_bool(value)?),
            );
        }
        "cache.auto_cleanup_threshold" => {
            let cache = table
                .entry("cache".to_string())
                .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
            let cache_table = cache
                .as_table_mut()
                .ok_or_else(|| IiError::ConfigParseError("[cache] must be a table".to_string()))?;
            cache_table.insert(
                "auto_cleanup_threshold".to_string(),
                toml::Value::String(value.to_string()),
            );
        }
        "worker_user" => {
            table.insert(
                "worker_user".to_string(),
                toml::Value::String(value.to_string()),
            );
        }
        _ => {
            return Err(IiError::ValidationError(format!(
                "Unknown configuration key '{}'",
                key
            )))
        }
    }
    Ok(())
}

fn key_source(config: &Config, key: &str) -> &'static str {
    let path = primary_config_path(config).ok();
    let Some(path) = path else {
        return "default";
    };
    if !path.exists() {
        return "default";
    }
    let Ok(content) = fs::read_to_string(&path) else {
        return "default";
    };
    let Ok(value) = content.parse::<toml::Value>() else {
        return "default";
    };
    let Some(table) = value.as_table() else {
        return "default";
    };
    let present = match key {
        "theme" => table.contains_key("theme"),
        "output.style" => table
            .get("output")
            .and_then(|v| v.as_table())
            .is_some_and(|t| t.contains_key("style")),
        "loading_animation" => table.contains_key("loading_animation"),
        "dry_run" => table.contains_key("dry_run"),
        "cache.directory" => table
            .get("cache")
            .and_then(|v| v.as_table())
            .is_some_and(|t| t.contains_key("directory")),
        "cache.auto_cleanup" => table
            .get("cache")
            .and_then(|v| v.as_table())
            .is_some_and(|t| t.contains_key("auto_cleanup")),
        "cache.auto_cleanup_threshold" => table
            .get("cache")
            .and_then(|v| v.as_table())
            .is_some_and(|t| t.contains_key("auto_cleanup_threshold")),
        "worker_user" => table.contains_key("worker_user"),
        _ => false,
    };
    if present {
        "file"
    } else {
        "default"
    }
}

fn redact_if_secret(key: &str, value: &str) -> String {
    // No secret keys are currently allowlisted; keep the hook for future keys.
    let _ = key;
    value.to_string()
}

/// Resolve config mode for early config-only commands.
pub fn determine_config_mode(system: bool, user: bool) -> Result<ConfigMode> {
    if system && user {
        return Err(IiError::ConfigParseError(
            "Cannot specify both --system and --user flags".to_string(),
        ));
    }
    if system {
        return Ok(ConfigMode::System);
    }
    if user {
        return Ok(ConfigMode::User);
    }
    if crate::security::Security::is_root() {
        Ok(ConfigMode::System)
    } else {
        Ok(ConfigMode::User)
    }
}
