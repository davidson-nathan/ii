use super::*;
use std::path::Path;

#[test]
fn test_cli_parsing() {
    let cli = Cli::parse_from(["ii", "install", "vim", "curl"]);
    match cli.command.expect("command should parse") {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["vim", "curl"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn history_list_filters_and_show_subcommand_parse() {
    let cli = Cli::parse_from([
        "ii",
        "history",
        "--limit",
        "10",
        "--package",
        "bat",
        "--operation",
        "install",
        "--source",
        "git-github",
        "--status",
        "ok",
        "--plain",
    ]);
    match cli.command.unwrap() {
        Commands::History {
            action,
            limit,
            package,
            operation,
            source,
            status,
            plain,
            json,
        } => {
            assert!(action.is_none());
            assert_eq!(limit, Some(10));
            assert_eq!(package.as_deref(), Some("bat"));
            assert_eq!(operation.as_deref(), Some("install"));
            assert_eq!(source.as_deref(), Some("git-github"));
            assert_eq!(status.as_deref(), Some("ok"));
            assert!(plain);
            assert!(!json);
        }
        _ => panic!("Expected History command"),
    }

    let cli = Cli::parse_from(["ii", "log", "show", "42"]);
    assert!(matches!(
        cli.command,
        Some(Commands::History {
            action: Some(HistoryAction::Show { id: 42 }),
            ..
        })
    ));
}

#[test]
fn history_plain_and_json_conflict() {
    assert!(Cli::try_parse_from(["ii", "history", "--plain", "--json"]).is_err());
}

#[test]
fn quiet_and_completions_parse() {
    let cli = Cli::parse_from(["ii", "-q", "completions", "fish"]);
    assert!(cli.quiet);
    assert!(matches!(
        cli.command,
        Some(Commands::Completions {
            shell: CompletionShell::Fish,
            workspace: None,
            force: false,
        })
    ));
}

#[test]
fn legacy_cross_is_rejected_as_unknown_command() {
    assert!(Cli::try_parse_from(["ii", "cross", "list"]).is_err());
    assert!(Cli::try_parse_from(["ii", "ri", "curl"]).is_err());
    assert!(Cli::try_parse_from(["ii", "ru"]).is_err());
    assert!(Cli::try_parse_from(["ii", "version"]).is_err());
    assert!(Cli::try_parse_from(["ii", "tar", "list"]).is_err());
    assert!(Cli::try_parse_from(["ii", "app-config", "list"]).is_err());
}

#[test]
fn install_yes_flag_parses() {
    let cli = Cli::parse_from(["ii", "-y", "install", "curl"]);
    assert!(cli.yes);
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => assert_eq!(packages, vec!["curl"]),
        _ => panic!("expected install"),
    }
}

#[test]
fn tlsh_completions_workspace_parses() {
    let cli = Cli::parse_from([
        "ii",
        "completions",
        "tlsh",
        "--workspace",
        "/work/project",
        "--force",
    ]);
    assert!(matches!(
        cli.command,
        Some(Commands::Completions {
            shell: CompletionShell::Tlsh,
            workspace: Some(path),
            force: true,
        }) if path == Path::new("/work/project")
    ));
}

#[test]
fn completions_force_requires_workspace() {
    assert!(Cli::try_parse_from(["ii", "completions", "tlsh", "--force"]).is_err());
}

#[test]
fn tlps_v030_completion_asset_is_bundled() {
    let asset = CompletionShell::Tlsh.asset();
    assert_eq!(asset, include_str!("../../completions/ii.tlps"));
    assert!(asset.contains("const completion = {"));
    assert!(asset.contains("default completion;"));
}

#[test]
fn config_actions_parse() {
    assert!(matches!(
        Cli::parse_from(["ii", "config", "check"]).command,
        Some(Commands::Config {
            action: ConfigAction::Check
        })
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "config", "get", "theme"]).command,
        Some(Commands::Config {
            action: ConfigAction::Get { key }
        }) if key == "theme"
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "config", "set", "theme", "dark"]).command,
        Some(Commands::Config {
            action: ConfigAction::Set { key, value }
        }) if key == "theme" && value == "dark"
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "config", "show"]).command,
        Some(Commands::Config {
            action: ConfigAction::Show
        })
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "config", "edit"]).command,
        Some(Commands::Config {
            action: ConfigAction::Edit
        })
    ));
}

#[test]
fn test_install_git_flags_parsing() {
    let cli = Cli::parse_from([
        "ii",
        "install",
        "git:https://github.com/sharkdp/bat",
        "--format",
        "tar.gz",
        "--asset",
        "bat-v0.24.0-x86_64-unknown-linux-gnu.tar.gz",
        "--prerelease",
        "--version",
        "v0.24.0",
        "--arch",
        "x86_64",
        "--libc",
        "gnu",
        "--refresh",
        "--slot",
        "nightly",
    ]);

    match cli.command.unwrap() {
        Commands::Install {
            packages,
            format,
            asset,
            prerelease,
            version,
            arch,
            libc,
            refresh,
            slot,
            ..
        } => {
            assert_eq!(packages, vec!["git:https://github.com/sharkdp/bat"]);
            assert_eq!(format, Some("tar.gz".to_string()));
            assert_eq!(
                asset,
                Some("bat-v0.24.0-x86_64-unknown-linux-gnu.tar.gz".to_string())
            );
            assert!(prerelease);
            assert_eq!(version, Some("v0.24.0".to_string()));
            assert_eq!(arch, Some("x86_64".to_string()));
            assert_eq!(libc, Some("gnu".to_string()));
            assert!(refresh);
            assert_eq!(slot.as_deref(), Some("nightly"));
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_global_prompt_flags_parsing() {
    let cli = Cli::parse_from(["ii", "--yes", "--non-interactive", "update"]);
    assert!(cli.yes);
    assert!(cli.non_interactive);
    match cli.command.unwrap() {
        Commands::Update { packages, .. } => {
            assert!(packages.is_empty());
        }
        _ => panic!("Expected Update command"),
    }
}

#[test]
fn legacy_no_confirm_and_no_parallel_are_rejected() {
    assert!(Cli::try_parse_from(["ii", "--no-confirm", "update"]).is_err());
    assert!(Cli::try_parse_from(["ii", "--no-parallel", "update"]).is_err());
}

#[test]
fn test_global_theme_flag_parsing() {
    let cli = Cli::parse_from(["ii", "--theme", "dark", "update"]);
    assert_eq!(cli.theme, Some("dark".to_string()));
}

#[test]
fn test_global_output_style_flag_parsing() {
    let cli = Cli::parse_from(["ii", "update", "--output-style", "compact"]);
    assert_eq!(cli.output_style, Some(output::OutputStyle::Compact));
}

#[test]
fn test_demo_command_parses() {
    let cli = Cli::parse_from([
        "ii",
        "--output-style",
        "compact",
        "demo",
        "--animation",
        "dots",
        "--name",
        "Ada",
        "--process",
        "install",
    ]);
    assert_eq!(cli.output_style, Some(output::OutputStyle::Compact));
    match cli.command.unwrap() {
        Commands::Demo {
            animation,
            process,
            name,
        } => {
            assert_eq!(animation.as_deref(), Some("dots"));
            assert_eq!(process, "install");
            assert_eq!(name.as_deref(), Some("Ada"));
        }
        _ => panic!("Expected Demo command"),
    }
}

#[test]
fn test_global_output_style_rejects_unknown_value() {
    let result = Cli::try_parse_from(["ii", "--output-style", "minimal", "update"]);
    let error = result.expect_err("unknown output styles must be rejected");
    assert!(error
        .to_string()
        .contains("Expected 'polished' or 'compact'"));
}

#[test]
fn test_global_debug_flags_parsing() {
    let cli = Cli::parse_from([
        "ii",
        "--debug",
        "--debug-log",
        "/tmp/ii-debug.log",
        "update",
    ]);
    assert!(cli.debug);
    assert_eq!(cli.debug_log, Some("/tmp/ii-debug.log".to_string()));
}

#[test]
fn test_update_specific_package_parsing() {
    let cli = Cli::parse_from(["ii", "update", "ii", "--refresh", "--check"]);
    match cli.command.unwrap() {
        Commands::Update {
            packages,
            refresh,
            all,
            check,
        } => {
            assert_eq!(packages, vec!["ii"]);
            assert!(refresh);
            assert!(!all);
            assert!(check);
        }
        _ => panic!("Expected Update command"),
    }
}

#[test]
fn update_scope_flags_parse_and_conflict() {
    for args in [
        ["ii", "update", "--all"].as_slice(),
        ["ii", "update", "--check"].as_slice(),
        ["ii", "update", "--all", "--check"].as_slice(),
    ] {
        assert!(Cli::try_parse_from(args).is_ok(), "{args:?}");
    }
    assert!(Cli::try_parse_from(["ii", "update", "--all", "foo"]).is_err());

    let cli = Cli::parse_from(["ii", "update", "--all", "--check"]);
    assert!(matches!(
        cli.command,
        Some(Commands::Update {
            all: true,
            check: true,
            ..
        })
    ));
}

#[test]
fn update_help_names_native_default() {
    use clap::CommandFactory;
    let mut command = Cli::command();
    let update = command
        .find_subcommand_mut("update")
        .expect("update subcommand");
    let help = update.render_long_help().to_string();
    assert!(help.contains("Default: native system update"), "{help}");
    assert!(help.contains("--all"), "{help}");
}

#[test]
fn test_run_command_family_background_and_slot() {
    let cases: &[(&[&str], &str, Option<&str>, bool)] = &[
        (
            &["ii", "run", "firefox@nightly", "-b"],
            "firefox@nightly",
            None,
            true,
        ),
        (
            &["ii", "run", "firefox", "--slot", "nightly", "--background"],
            "firefox",
            Some("nightly"),
            true,
        ),
        (&["ii", "run", "firefox"], "firefox", None, false),
    ];
    for (args, package, slot, background) in cases {
        let cli = Cli::parse_from(*args);
        match cli.command.unwrap() {
            Commands::Run {
                package: p,
                slot: s,
                background: b,
            } => {
                assert_eq!(p, *package, "args={:?}", args);
                assert_eq!(s.as_deref(), *slot, "args={:?}", args);
                assert_eq!(b, *background, "args={:?}", args);
            }
            _ => panic!("Expected Run command for {:?}", args),
        }
    }
}

#[test]
fn test_tool_run_trailing_args_and_separator() {
    let cli = Cli::parse_from(["ii", "tool", "run", "node@20", "--", "--version"]);
    match cli.command.unwrap() {
        Commands::Tool {
            action: ToolAction::Run { name, args },
        } => {
            assert_eq!(name, "node@20");
            assert_eq!(args, vec!["--version"]);
        }
        _ => panic!("Expected tool run"),
    }

    let cli = Cli::parse_from(["ii", "tool", "run", "go", "version"]);
    match cli.command.unwrap() {
        Commands::Tool {
            action: ToolAction::Run { name, args },
        } => {
            assert_eq!(name, "go");
            assert_eq!(args, vec!["version"]);
        }
        _ => panic!("Expected tool run"),
    }
}

#[test]
fn test_tool_and_customize_surface() {
    assert!(matches!(
        Cli::parse_from(["ii", "tool", "list"]).command,
        Some(Commands::Tool {
            action: ToolAction::List { .. }
        })
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "tool", "prune"]).command,
        Some(Commands::Tool {
            action: ToolAction::Prune { .. }
        })
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "customize", "list"]).command,
        Some(Commands::Customize {
            action: CustomizeAction::List
        })
    ));
}

#[test]
fn test_info_and_status_parse() {
    let cli = Cli::parse_from(["ii", "info", "bat", "--json"]);
    match cli.command.unwrap() {
        Commands::Info { package, json } => {
            assert_eq!(package, "bat");
            assert!(json);
        }
        _ => panic!("Expected Info"),
    }
    let cli = Cli::parse_from(["ii", "status", "--json"]);
    assert!(matches!(cli.command, Some(Commands::Status { json: true })));
}

#[test]
fn test_shortcut_install_parsing() {
    let args = crate::cli::shortcuts::expand_args(["ii", "git:https://github.com/sharkdp/bat"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["git:https://github.com/sharkdp/bat"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_install_keeps_slot_after_package() {
    let args = crate::cli::shortcuts::expand_args(["ii", "firefox", "--slot", "nightly"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Install { packages, slot, .. } => {
            assert_eq!(packages, vec!["firefox"]);
            assert_eq!(slot.as_deref(), Some("nightly"));
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_spaced_git_prefix_parsing() {
    let args = crate::cli::shortcuts::expand_args(["ii", "git:", "opencode"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["git:opencode"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn legacy_bare_git_prefix_expands_to_update_refresh() {
    let args = crate::cli::shortcuts::expand_args(["ii", "git:"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Update {
            packages,
            refresh,
            all,
            check,
        } => {
            assert_eq!(packages, vec!["git:"]);
            assert!(refresh);
            assert!(!all);
            assert!(!check);
        }
        _ => panic!("Expected Update command"),
    }
}

#[test]
fn test_canonical_selectors_have_named_coverage() {
    for selector in [
        "sys:", "git:", "deb:", "rpm:", "tar:", "zst:", "app:", "fpk:",
    ] {
        let args = crate::cli::shortcuts::expand_args(["ii", selector]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Update {
                packages, refresh, ..
            } => {
                assert_eq!(packages, vec![selector]);
                assert!(refresh);
            }
            _ => panic!("Expected update --refresh for {selector}"),
        }
    }
}

#[test]
fn test_repo_add_parsing() {
    let cli = Cli::parse_from([
        "ii",
        "repo",
        "add",
        "deb",
        "my-repo",
        "https://example.com/repo",
        "--dist",
        "jammy",
        "--component",
        "main",
    ]);
    match cli.command.unwrap() {
        Commands::Repo { action } => match action {
            RepoAction::Add {
                repo_type,
                name,
                url,
                dist,
                component,
                extra_args,
                ..
            } => {
                assert_eq!(repo_type, RepoTypeArg::Deb);
                assert_eq!(name, "my-repo");
                assert_eq!(url, "https://example.com/repo");
                assert_eq!(dist, Some("jammy".to_string()));
                assert_eq!(component, Some("main".to_string()));
                assert!(extra_args.is_empty());
            }
            _ => panic!("Expected Add action"),
        },
        _ => panic!("Expected Repo command"),
    }
}

#[test]
fn test_repo_list_and_status_json() {
    assert!(matches!(
        Cli::parse_from(["ii", "repo", "list", "--json"]).command,
        Some(Commands::Repo {
            action: RepoAction::List { json: true }
        })
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "repo", "status", "--json"]).command,
        Some(Commands::Repo {
            action: RepoAction::Status { json: true }
        })
    ));
    assert!(matches!(
        Cli::parse_from(["ii", "repo", "prune"]).command,
        Some(Commands::Repo {
            action: RepoAction::Prune
        })
    ));
}

#[test]
fn test_cleanup_parsing() {
    let cli = Cli::parse_from(["ii", "cleanup", "--expired", "--downloads"]);
    match cli.command.unwrap() {
        Commands::Cleanup {
            all,
            expired,
            downloads,
            git,
            repo,
        } => {
            assert!(!all);
            assert!(expired);
            assert!(downloads);
            assert!(!git);
            assert!(!repo);
        }
        _ => panic!("Expected Cleanup command"),
    }
}

#[test]
fn test_list_command_family_filters() {
    type ListFilterCase<'a> = (
        &'a [&'a str],
        Option<&'a str>,
        Option<&'a str>,
        bool,
        bool,
        bool,
    );
    let cases: &[ListFilterCase] = &[
        (&["ii", "list"], None, None, false, false, false),
        (
            &["ii", "list", "git:"],
            Some("git:"),
            None,
            false,
            false,
            false,
        ),
        (
            &["ii", "list", "--name", "firefox", "--json"],
            None,
            Some("firefox"),
            false,
            false,
            true,
        ),
        (
            &[
                "ii",
                "list",
                "tar:",
                "--name",
                "vscode",
                "--updates",
                "--slots",
            ],
            Some("tar:"),
            Some("vscode"),
            true,
            true,
            false,
        ),
    ];
    for (args, type_filter, name, updates, slots, json) in cases {
        let cli = Cli::parse_from(*args);
        match cli.command.unwrap() {
            Commands::List {
                type_filter: tf,
                name: n,
                updates: u,
                slots: s,
                json: j,
            } => {
                assert_eq!(tf.as_deref(), *type_filter, "args={:?}", args);
                assert_eq!(n.as_deref(), *name, "args={:?}", args);
                assert_eq!(u, *updates, "args={:?}", args);
                assert_eq!(s, *slots, "args={:?}", args);
                assert_eq!(j, *json, "args={:?}", args);
            }
            _ => panic!("Expected List command for {:?}", args),
        }
    }
}

#[test]
fn test_purge_all_slots_parses() {
    let cli = Cli::parse_from(["ii", "purge", "firefox", "--all-slots"]);
    match cli.command.unwrap() {
        Commands::Purge {
            packages,
            all_slots,
        } => {
            assert_eq!(packages, vec!["firefox"]);
            assert!(all_slots);
        }
        _ => panic!("Expected Purge"),
    }
}

#[test]
fn test_undo_parsing() {
    let cli = Cli::parse_from(["ii", "undo", "5"]);
    match cli.command.unwrap() {
        Commands::Undo { id } => {
            assert_eq!(id, Some(5));
        }
        _ => panic!("Expected Undo command"),
    }
}

#[test]
fn test_redo_parsing() {
    let cli = Cli::parse_from(["ii", "redo", "5"]);
    match cli.command.unwrap() {
        Commands::Redo { id } => {
            assert_eq!(id, Some(5));
        }
        _ => panic!("Expected Redo command"),
    }
}

#[test]
fn runtime_overrides_from_cli() {
    let cli = Cli::parse_from([
        "ii",
        "--dry-run",
        "--yes",
        "--non-interactive",
        "--quiet",
        "--concurrent",
        "1",
        "--no-progress",
        "--no-color",
        "list",
    ]);
    let overrides = RuntimeOverrides::from_cli(&cli).unwrap();
    assert!(overrides.dry_run);
    assert!(overrides.yes);
    assert!(overrides.non_interactive);
    assert!(overrides.quiet);
    assert_eq!(overrides.concurrent, 1);
    assert!(overrides.no_progress);
    assert!(overrides.no_color);
    assert_eq!(overrides.verbosity(), output::Verbosity::Quiet);
}

#[test]
fn runtime_overrides_system_user_conflict() {
    // clap rejects the conflict at parse time.
    assert!(Cli::try_parse_from(["ii", "--system", "--user", "list"]).is_err());
}

#[test]
fn presentation_flags_parse() {
    let cli = Cli::parse_from(["ii", "--no-progress", "--no-color", "-q", "status"]);
    assert!(cli.no_progress);
    assert!(cli.no_color);
    assert!(cli.quiet);
}

#[test]
fn search_repo_and_json_parse() {
    let cli = Cli::parse_from(["ii", "search", "curl", "--repo", "--json"]);
    match cli.command.unwrap() {
        Commands::Search {
            package,
            repo,
            json,
        } => {
            assert_eq!(package, "curl");
            assert!(repo);
            assert!(json);
        }
        _ => panic!("Expected Search"),
    }
}

#[test]
fn help_lists_canonical_commands() {
    use clap::CommandFactory;
    let mut cmd = Cli::command();
    let help = cmd.render_long_help().to_string();
    for name in [
        "install",
        "remove",
        "purge",
        "update",
        "refresh",
        "run",
        "list",
        "info",
        "search",
        "history",
        "status",
        "repo",
        "tool",
        "config",
        "customize",
        "build",
        "cleanup",
        "demo",
    ] {
        assert!(help.contains(name), "help missing {name}");
    }
    for legacy in ["cross", "ri", "ru", "app-config"] {
        // Subcommand names should not appear as top-level commands.
        // "tar" may appear in docs text for source prefixes; ensure command form is absent.
        assert!(
            !help.contains(&format!("  {legacy} ")),
            "help still lists legacy {legacy}"
        );
    }
}

#[test]
fn exit_code_mapping_covers_categories() {
    use crate::core::errors::IiError;
    assert_eq!(IiError::ValidationError("x".into()).exit_code(), 2);
    assert_eq!(IiError::PackageNotInstalled("x".into()).exit_code(), 3);
    assert_eq!(IiError::BuildFailed("x".into()).exit_code(), 4);
    assert_eq!(IiError::DownloadFailed("x".into()).exit_code(), 5);
    assert_eq!(IiError::VerificationFailed("x".into()).exit_code(), 6);
    assert_eq!(IiError::Unknown("x".into()).exit_code(), 1);
}
