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
fn cross_subcommand_surface_parses() {
    let cli = Cli::parse_from(["ii", "cross", "list"]);
    assert!(matches!(
        cli.command,
        Some(Commands::Cross {
            action: CrossAction::List { .. },
        })
    ));

    let cli = Cli::parse_from(["ii", "cross", "search", "vim"]);
    assert!(matches!(
        cli.command,
        Some(Commands::Cross {
            action: CrossAction::Search { package },
        }) if package == "vim"
    ));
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
fn tlsh_completion_asset_is_bundled() {
    assert_eq!(
        CompletionShell::Tlsh.asset(),
        include_str!("../../completions/ii.tlps")
    );
}

#[test]
fn config_check_parses() {
    let cli = Cli::parse_from(["ii", "config", "check"]);
    assert!(matches!(
        cli.command,
        Some(Commands::Config {
            action: ConfigAction::Check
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
            component: _,
            link_all: _,
            desktop: _,
            cli: _,
            name: _,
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
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_install_git_asset_index_parsing() {
    let cli = Cli::parse_from([
        "ii",
        "install",
        "git:https://github.com/sharkdp/bat",
        "--asset",
        "2",
    ]);

    match cli.command.unwrap() {
        Commands::Install { asset, .. } => {
            assert_eq!(asset, Some("2".to_string()));
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_global_prompt_flags_parsing() {
    let cli = Cli::parse_from(["ii", "--yes", "--no-confirm", "update"]);
    assert!(cli.yes);
    assert!(cli.no_confirm);
    match cli.command.unwrap() {
        Commands::Update { packages } => {
            assert!(packages.is_empty());
        }
        _ => panic!("Expected Update command"),
    }
}

#[test]
fn test_global_theme_flag_parsing() {
    let cli = Cli::parse_from(["ii", "--theme", "dark", "update"]);
    assert_eq!(cli.theme, Some("dark".to_string()));
    match cli.command.unwrap() {
        Commands::Update { packages } => {
            assert!(packages.is_empty());
        }
        _ => panic!("Expected Update command"),
    }
}

#[test]
fn test_global_output_style_flag_parsing() {
    let cli = Cli::parse_from(["ii", "update", "--output-style", "compact"]);
    assert_eq!(cli.output_style, Some(output::OutputStyle::Compact));
}

#[test]
fn test_demo_with_output_style_compact_parses_and_carries_style() {
    // `ii --output-style compact --demo --name Ada` must parse with the
    // selected style preserved on the Cli, so the demo early-return can
    // apply it. The runtime application happens in `main::run`.
    let cli = Cli::parse_from(["ii", "--output-style", "compact", "--demo", "--name", "Ada"]);
    assert_eq!(cli.output_style, Some(output::OutputStyle::Compact));
    assert!(cli.demo);
    assert_eq!(cli.name.as_deref(), Some("Ada"));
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
fn test_global_debug_flags_parse_after_subcommand() {
    let cli = Cli::parse_from([
        "ii",
        "install",
        "git:https://github.com/sharkdp/bat",
        "--debug-log",
        "tmp.log",
    ]);

    assert_eq!(cli.debug_log, Some("tmp.log".to_string()));
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["git:https://github.com/sharkdp/bat"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_update_specific_package_parsing() {
    let cli = Cli::parse_from(["ii", "update", "ii"]);
    match cli.command.unwrap() {
        Commands::Update { packages } => {
            assert_eq!(packages, vec!["ii"]);
        }
        _ => panic!("Expected Update command"),
    }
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
fn test_shortcut_install_keeps_global_options_after_package() {
    let args = crate::cli::shortcuts::expand_args(["ii", "firefox", "--slot", "nightly"]);
    let cli = Cli::parse_from(args);
    assert_eq!(cli.slot.as_deref(), Some("nightly"));
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["firefox"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_spaced_git_prefix_parsing() {
    // `ii git: opencode` must round-trip to install git:opencode.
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
fn test_shortcut_spaced_multi_package_parsing() {
    // `ii git: opencode other-pkg` must round-trip to a multi-package
    // install where only the first package gets the prefix joined on.
    let args = crate::cli::shortcuts::expand_args(["ii", "git:", "opencode", "other-pkg"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["git:opencode", "other-pkg"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_spaced_deb_prefix_parsing() {
    let args = crate::cli::shortcuts::expand_args(["ii", "deb:", "pkg1", "pkg2"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["deb:pkg1", "pkg2"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_spaced_right_prefix_parsing() {
    // `:tar pkg` must round-trip to install :tarpkg.
    let args = crate::cli::shortcuts::expand_args(["ii", ":tar", "pkg"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec![":tarpkg"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_spaced_prefix_keeps_trailing_global_option() {
    let args = crate::cli::shortcuts::expand_args(["ii", "git:", "opencode", "--slot", "nightly"]);
    let cli = Cli::parse_from(args);
    assert_eq!(cli.slot.as_deref(), Some("nightly"));
    match cli.command.unwrap() {
        Commands::Install { packages, .. } => {
            assert_eq!(packages, vec!["git:opencode"]);
        }
        _ => panic!("Expected Install command"),
    }
}

#[test]
fn test_shortcut_bare_git_prefix_still_expands_to_ru() {
    // `ii git:` (no following positional) must still expand to `ru git:`.
    let args = crate::cli::shortcuts::expand_args(["ii", "git:"]);
    let cli = Cli::parse_from(args);
    match cli.command.unwrap() {
        Commands::Ru { type_filter } => {
            assert_eq!(type_filter.as_deref(), Some("git:"));
        }
        _ => panic!("Expected Ru command"),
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
fn test_repo_add_parsing_positional() {
    let cli = Cli::parse_from([
        "ii",
        "repo",
        "add",
        "deb",
        "my-repo",
        "https://example.com/repo",
        "jammy",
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
                assert_eq!(dist, None);
                assert_eq!(component, None);
                assert_eq!(extra_args, vec!["jammy", "main"]);
            }
            _ => panic!("Expected Add action"),
        },
        _ => panic!("Expected Repo command"),
    }
}

#[test]
fn test_repo_add_parsing_with_key_url_and_no_key_flag() {
    let cli = Cli::parse_from([
        "ii",
        "repo",
        "add",
        "rpm",
        "signed-rpm",
        "https://example.com/rpm",
        "--key-url",
        "https://example.com/keys/rpm.asc",
        "--no-key",
    ]);
    match cli.command.unwrap() {
        Commands::Repo { action } => match action {
            RepoAction::Add {
                repo_type,
                name,
                url,
                key_url,
                no_key,
                ..
            } => {
                assert_eq!(repo_type, RepoTypeArg::Rpm);
                assert_eq!(name, "signed-rpm");
                assert_eq!(url, "https://example.com/rpm");
                assert_eq!(
                    key_url,
                    Some("https://example.com/keys/rpm.asc".to_string())
                );
                assert!(no_key);
            }
            _ => panic!("Expected Add action"),
        },
        _ => panic!("Expected Repo command"),
    }
}

#[test]
fn test_repo_add_tarball_parsing_with_install_path_and_archive_type() {
    let cli = Cli::parse_from([
        "ii",
        "repo",
        "add",
        "tarball",
        "tools",
        "https://example.com/tarballs",
        "--archive-type",
        "tar.xz",
        "--install-path",
        "/opt/ii/apps",
    ]);
    match cli.command.unwrap() {
        Commands::Repo { action } => match action {
            RepoAction::Add {
                repo_type,
                name,
                url,
                archive_type,
                install_path,
                ..
            } => {
                assert_eq!(repo_type, RepoTypeArg::Tarball);
                assert_eq!(name, "tools");
                assert_eq!(url, "https://example.com/tarballs");
                assert_eq!(archive_type, Some("tar.xz".to_string()));
                assert_eq!(install_path, Some("/opt/ii/apps".to_string()));
            }
            _ => panic!("Expected Add action"),
        },
        _ => panic!("Expected Repo command"),
    }
}

#[test]
fn test_history_parsing() {
    let cli = Cli::parse_from(["ii", "history", "--limit", "20"]);
    match cli.command.unwrap() {
        Commands::History {
            limit,
            package,
            operation,
            source,
            ..
        } => {
            assert_eq!(limit, Some(20));
            assert!(package.is_none());
            assert!(operation.is_none());
            assert!(source.is_none());
        }
        _ => panic!("Expected History command"),
    }
}

#[test]
fn test_history_filter_parsing() {
    let cli = Cli::parse_from([
        "ii",
        "history",
        "--package",
        "bat",
        "--operation",
        "install",
        "--source",
        "git-github",
    ]);

    match cli.command.unwrap() {
        Commands::History {
            limit,
            package,
            operation,
            source,
            ..
        } => {
            assert!(limit.is_none());
            assert_eq!(package.as_deref(), Some("bat"));
            assert_eq!(operation.as_deref(), Some("install"));
            assert_eq!(source.as_deref(), Some("git-github"));
        }
        _ => panic!("Expected History command"),
    }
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
fn test_cross_remove_parsing() {
    let cli = Cli::parse_from(["ii", "cross", "remove", "vscode"]);
    match cli.command.unwrap() {
        Commands::Cross { action } => match action {
            CrossAction::Remove { packages } => {
                assert_eq!(packages, vec!["vscode"]);
            }
            _ => panic!("Expected Cross remove action"),
        },
        _ => panic!("Expected Cross command"),
    }
}

#[test]
fn test_list_command_family_filters() {
    type ListFilterCase<'a> = (&'a [&'a str], Option<&'a str>, Option<&'a str>, bool, bool);
    let cases: &[ListFilterCase] = &[
        (&["ii", "list"], None, None, false, false),
        (&["ii", "list", "git:"], Some("git:"), None, false, false),
        (
            &["ii", "list", "--name", "firefox"],
            None,
            Some("firefox"),
            false,
            false,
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
        ),
    ];
    for (args, type_filter, name, updates, slots) in cases {
        let cli = Cli::parse_from(*args);
        match cli.command.unwrap() {
            Commands::List {
                type_filter: tf,
                name: n,
                updates: u,
                slots: s,
            } => {
                assert_eq!(tf.as_deref(), *type_filter, "args={:?}", args);
                assert_eq!(n.as_deref(), *name, "args={:?}", args);
                assert_eq!(u, *updates, "args={:?}", args);
                assert_eq!(s, *slots, "args={:?}", args);
            }
            _ => panic!("Expected List command for {:?}", args),
        }
    }
}

#[test]
fn test_cross_install_parsing_preserves_all_cross_package_prefixes() {
    let cli = Cli::parse_from([
        "ii",
        "cross",
        "install",
        "deb:curl",
        "rpm:nginx",
        "tar:vscode",
        "tarball:zed",
    ]);
    match cli.command.unwrap() {
        Commands::Cross { action } => match action {
            CrossAction::Install { packages, .. } => {
                assert_eq!(
                    packages,
                    vec!["deb:curl", "rpm:nginx", "tar:vscode", "tarball:zed"]
                );
            }
            _ => panic!("Expected Cross install action"),
        },
        _ => panic!("Expected Cross command"),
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
fn test_undo_without_id_parsing() {
    let cli = Cli::parse_from(["ii", "undo"]);
    match cli.command.unwrap() {
        Commands::Undo { id } => {
            assert_eq!(id, None);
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
