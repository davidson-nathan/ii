//! App configuration management command handler

use crate::cli::output::Output;
use crate::cli::AppConfigAction;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::models::app_config::{AppConfig, AppConfigManager, HookConfig, HookType};

/// App configuration management
pub async fn cmd_app_config(config: &Config, action: AppConfigAction) -> Result<()> {
    match action {
        AppConfigAction::List => {
            cmd_app_config_list(config).await?;
        }
        AppConfigAction::Show { package } => {
            cmd_app_config_show(config, &package).await?;
        }
        AppConfigAction::Set {
            package,
            custom_name,
            custom_desktop,
            post_hook,
        } => {
            cmd_app_config_set(config, &package, custom_name, custom_desktop, post_hook).await?;
        }
        AppConfigAction::Edit { package } => {
            cmd_app_config_edit(config, &package).await?;
        }
        AppConfigAction::Delete { package } => {
            cmd_app_config_delete(config, &package).await?;
        }
    }
    Ok(())
}

/// List all packages with customizations
pub async fn cmd_app_config_list(config: &Config) -> Result<()> {
    tracing::info!("Listing app configurations");

    let out = Output::new();

    let manager = AppConfigManager::new(config)?;
    let configs = manager.list()?;

    out.header("App Configurations");

    if configs.is_empty() {
        out.print("No app configurations found.");
        out.blank();
        out.print("Use 'ii app-config set <package> [options]' to add customizations.");
        return Ok(());
    }

    for config in &configs {
        out.print(format!("Package: {}", config.package_name));

        if let Some(name) = &config.custom_name {
            out.print(format!("  Custom Name: {}", name));
        }

        if let Some(desktop) = &config.custom_desktop {
            out.print(format!("  Custom Desktop: {}", desktop));
        }

        if let Some(hook) = &config.post_hook {
            out.print(format!(
                "  Post Hook: {} ({})",
                hook.script_path,
                if hook.enabled { "enabled" } else { "disabled" }
            ));
        }

        if let Some(hook) = &config.pre_hook {
            out.print(format!(
                "  Pre Hook: {} ({})",
                hook.script_path,
                if hook.enabled { "enabled" } else { "disabled" }
            ));
        }

        out.blank();
    }

    out.print("Use 'ii app-config show <package>' to view full configuration.");
    out.print("Use 'ii app-config edit <package>' to edit configuration.");
    out.print("Use 'ii app-config delete <package>' to remove configuration.");

    Ok(())
}

/// Show configuration for a specific package
pub async fn cmd_app_config_show(config: &Config, package: &str) -> Result<()> {
    tracing::info!("Showing app configuration for: {}", package);

    let out = Output::new();

    let manager = AppConfigManager::new(config)?;
    let app_config = manager.load(package)?;

    match app_config {
        Some(cfg) => {
            out.header(format!("App Configuration: {}", package));
            out.print(format!("Package Name: {}", cfg.package_name));

            if let Some(name) = &cfg.custom_name {
                out.print(format!("Custom Name: {}", name));
            } else {
                out.print("Custom Name: (not set)");
            }

            if let Some(desktop) = &cfg.custom_desktop {
                out.print(format!("Custom Desktop: {}", desktop));
            } else {
                out.print("Custom Desktop: (not set)");
            }

            if let Some(hook) = &cfg.post_hook {
                out.print("Post Hook:");
                out.print(format!("  Script: {}", hook.script_path));
                out.print(format!("  Enabled: {}", hook.enabled));
            } else {
                out.print("Post Hook: (not set)");
            }

            if let Some(hook) = &cfg.pre_hook {
                out.print("Pre Hook:");
                out.print(format!("  Script: {}", hook.script_path));
                out.print(format!("  Enabled: {}", hook.enabled));
            } else {
                out.print("Pre Hook: (not set)");
            }

            out.blank();
            out.print(format!(
                "Use 'ii app-config edit {}' to modify this configuration.",
                package
            ));
        }
        None => {
            out.print(format!("No configuration found for package: {}", package));
            out.blank();
            out.print(format!(
                "Use 'ii app-config set {} [options]' to add customizations.",
                package
            ));
        }
    }

    Ok(())
}

/// Set configuration for a package
pub async fn cmd_app_config_set(
    config: &Config,
    package: &str,
    custom_name: Option<String>,
    custom_desktop: Option<String>,
    post_hook: Option<String>,
) -> Result<()> {
    tracing::info!("Setting app configuration for: {}", package);

    let out = Output::new();

    let manager = AppConfigManager::new(config)?;
    let mut app_config = manager
        .load(package)?
        .unwrap_or_else(|| AppConfig::new(package.to_string()));

    if let Some(name) = custom_name {
        app_config.custom_name = Some(name);
        out.print(format!("Set custom name for: {}", package));
    }

    if let Some(desktop) = custom_desktop {
        app_config.custom_desktop = Some(desktop);
        out.print(format!("Set custom desktop for: {}", package));
    }

    if let Some(hook_path) = post_hook {
        let hook = HookConfig {
            hook_type: HookType::Post,
            script_path: hook_path,
            enabled: true,
        };
        app_config.post_hook = Some(hook);
        out.print(format!("Set post hook for: {}", package));
    }

    manager.save(&app_config)?;
    out.blank();
    out.print(format!("Configuration saved for: {}", package));
    out.blank();
    out.print(format!(
        "Use 'ii app-config show {}' to view the configuration.",
        package
    ));

    Ok(())
}

/// Edit configuration for a package
pub async fn cmd_app_config_edit(config: &Config, package: &str) -> Result<()> {
    tracing::info!("Editing app configuration for: {}", package);

    let out = Output::new();

    let manager = AppConfigManager::new(config)?;
    let config_path = manager.config_path(package)?;

    if !config_path.exists() {
        out.print(format!("No configuration found for package: {}", package));
        out.blank();
        out.print(format!(
            "Use 'ii app-config set {} [options]' to add customizations.",
            package
        ));
        return Ok(());
    }

    // Open the config file in the default editor
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
    let status = std::process::Command::new(&editor)
        .arg(&config_path)
        .status()
        .map_err(|e| {
            crate::core::errors::IiError::CommandFailed(format!("Failed to open editor: {}", e))
        })?;

    if status.success() {
        out.print(format!("Configuration edited for: {}", package));
        out.blank();
        out.print(format!(
            "Use 'ii app-config show {}' to view the updated configuration.",
            package
        ));
    } else {
        out.error("Editor exited with non-zero status");
    }

    Ok(())
}

/// Delete configuration for a package
pub async fn cmd_app_config_delete(config: &Config, package: &str) -> Result<()> {
    tracing::info!("Deleting app configuration for: {}", package);

    let out = Output::new();

    let manager = AppConfigManager::new(config)?;

    if !manager.has_config(package) {
        out.print(format!("No configuration found for package: {}", package));
        return Ok(());
    }

    manager.delete(package)?;
    out.print(format!("Configuration deleted for: {}", package));

    Ok(())
}

/// Synchronous wrapper for cmd_app_config
pub fn cmd_app_config_sync(config: &Config, action: AppConfigAction) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_app_config(config, action))
}
