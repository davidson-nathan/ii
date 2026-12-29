//! Commands for language-owned runtimes.
use crate::app::language::{catalog, environment, store, workflow, LanguageTarget};
use crate::cli::output::{CellColor, Column, Output, OutputStyle, Row, Table};
use crate::cli::LanguageAction;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;

fn invalid(message: String) -> IiError {
    IiError::InvalidOperation(message)
}

pub async fn cmd_language(
    config: &Config,
    history: &History,
    action: LanguageAction,
    prompt: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    match action {
        LanguageAction::Install {
            language,
            version,
            channel,
            toolchain,
            provider,
            package_manager,
            slot,
            garden,
        } => {
            let mut target = LanguageTarget::parse(&language).map_err(invalid)?;
            let selections = usize::from(version.is_some())
                + usize::from(channel.is_some())
                + usize::from(toolchain.is_some());
            if selections > 1 || (target.version.is_some() && selections > 0) {
                return Err(invalid(
                    "select only one version, channel or toolchain".into(),
                ));
            }
            let native = matches!(target.ecosystem.as_str(), "c" | "c++");
            if native {
                if channel.is_some() || version.is_some() || target.version.is_some() {
                    return Err(invalid(
                        "C/C++ versions are selected by the system distribution".into(),
                    ));
                }
                if let Some(compiler) = &toolchain {
                    if !matches!(compiler.as_str(), "gcc" | "clang") {
                        return Err(invalid("select gcc or clang".into()));
                    }
                }
                target.toolchain = toolchain.clone();
            } else if (channel.is_some() || toolchain.is_some()) && target.ecosystem != "rust" {
                return Err(invalid(
                    "channels and toolchains are supported by Rust".into(),
                ));
            }
            if !native {
                if let Some(v) = version.or(channel.clone()).or(toolchain.clone()) {
                    target.set_version(&v).map_err(invalid)?;
                }
                target.channel = channel;
                target.toolchain = toolchain;
            }
            if let Some(p) = provider {
                target.select_provider(&p).map_err(invalid)?;
            }
            if let Some(m) = package_manager {
                target.select_manager(&m).map_err(invalid)?;
            }
            if garden && target.ecosystem != "tulipscript" {
                return Err(invalid("--garden requires tulipscript".into()));
            }
            target.slot = slot;
            target.system = environment::system_root(config);
            workflow::install(config, history, target, prompt).await?;
            crate::cli::shell_setup::offer(config, prompt);
            Ok(())
        }
        LanguageAction::Remove { language } => {
            let mut target = workflow::parse(&language)?;
            target.system = environment::system_root(config);
            workflow::remove_target(config, history, target, prompt, true).await
        }
        LanguageAction::Update { language, slot } => {
            if slot.is_some() && language.contains('@') {
                return Err(invalid("select the slot with either @ or --slot".into()));
            }
            let selection = match slot {
                Some(slot) => format!("{language}@{slot}"),
                None => language,
            };
            workflow::update(config, history, &selection, prompt).await
        }
        LanguageAction::Default { language, version } => {
            workflow::select(config, history, &language, &version)
        }
        LanguageAction::Tool { language, args } => {
            workflow::execute(config, history, &language, &args).await
        }
        LanguageAction::List { json } => {
            let records = store::list(&history.db, None)?;
            if json {
                let output = records.iter().map(|(r, default)| serde_json::json!({
                    "language": r.target.ecosystem, "version": r.artifact.version, "slot": r.slot,
                    "provider": r.target.provider, "package_manager": r.target.package_manager,
                    "component": r.target.component, "scope": if r.target.system { "system" } else { "user" },
                    "default": default, "binaries": r.binaries, "environment": r.environment,
                })).collect::<Vec<_>>();
                out.print(serde_json::to_string_pretty(&output)?);
            } else if records.is_empty() {
                out.print("No languages installed.");
            } else if out.style() == OutputStyle::Polished {
                out.header("Language runtimes");
                let mut table = Table::new()
                    .column(Column::new("Language", 12).color(CellColor::Bold))
                    .add_column("Version", 12)
                    .add_column("Slot", 12)
                    .add_column("Default", 8);
                for (r, default) in records {
                    table = table.add_row(
                        Row::new()
                            .cell(r.target.ecosystem)
                            .cell(r.artifact.version)
                            .cell(r.slot)
                            .cell_with_color(
                                if default { "✓ Yes" } else { "–" },
                                if default {
                                    CellColor::Green
                                } else {
                                    CellColor::Dim
                                },
                            ),
                    );
                }
                out.table(&table);
            } else {
                out.print("LANGUAGE\tVERSION\tSLOT\tDEFAULT");
                for (r, default) in records {
                    out.print(format!(
                        "{}\t{}\t{}\t{}",
                        r.target.ecosystem,
                        r.artifact.version,
                        r.slot,
                        if default { "yes" } else { "no" }
                    ));
                }
            }
            Ok(())
        }
        LanguageAction::Info { language, json } => language_info(history, &language, json),
        LanguageAction::ShellSetup {
            shell,
            check,
            remove,
        } => crate::cli::shell_setup::run(config, shell, check, remove, prompt),
        LanguageAction::ShellInit { shell } => {
            print!(
                "{}",
                environment::launcher_shell_init(shell, &environment::launcher_paths())
            );
            print!(
                "{}",
                environment::shell_init(shell, &workflow::paths(config, history)?)
            );
            print!(
                "{}",
                environment::shell_variables(shell, &workflow::shell_variables(config, history)?)
            );
            Ok(())
        }
    }
}

/// Show catalog details and locally installed slots for a language selector.
pub fn language_info(history: &History, language: &str, json: bool) -> Result<()> {
    let target = workflow::parse(language)?;
    let spec =
        catalog::find(&target.ecosystem).ok_or_else(|| invalid("unknown language".into()))?;
    let providers = spec
        .providers
        .iter()
        .map(|p| catalog::provider_name(*p))
        .collect::<Vec<_>>();
    let records = store::list(&history.db, Some(&target.ecosystem))?;
    let installed = records.iter().map(|(record, default)| serde_json::json!({
        "version": record.artifact.version, "slot": record.slot, "default": default,
        "provider": catalog::provider_name(record.target.provider), "binaries": record.binaries,
    })).collect::<Vec<_>>();
    let out = Output::new();
    if json {
        out.print(serde_json::to_string_pretty(&serde_json::json!({
            "language": spec.name, "description": spec.description, "providers": providers,
            "provider": catalog::provider_name(target.provider), "package_manager": target.package_manager,
            "managers": spec.managers, "strategy": spec.strategy, "integrity": spec.integrity,
            "dependencies": spec.dependencies, "system_only": spec.system_only, "installed": installed,
        }))?);
    } else {
        out.header(format!("{} — {}", spec.name, spec.description));
        out.key_value("Providers", providers.join(", "));
        out.key_value(
            "Package managers",
            spec.managers
                .iter()
                .map(|m| m.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.key_value("System only", spec.system_only.to_string());
        if records.is_empty() {
            out.info("No installed slots.");
        } else {
            out.subheader("Installed slots");
            for (record, default) in records {
                out.print(format!(
                    "  {}  {}{}",
                    record.slot,
                    record.artifact.version,
                    if default { "  (default)" } else { "" }
                ));
            }
        }
    }
    Ok(())
}
