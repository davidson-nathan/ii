//! Public CLI command grammar, output, and safety contract.
//!
//! These tests exercise parsing and safe bare-invocation behavior without
//! mutating a host package manager.

use clap::Parser;
use ii::cli::shortcuts::expand_args;
use ii::{Cli, Commands, RuntimeOverrides};

#[test]
fn update_dry_run_does_not_create_user_state() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ii"))
        .args(["--user", "--dry-run", "update", "all:", "--refresh"])
        .env("HOME", root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("II_DATABASE_PATH", root.join("ii.db"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Would update"));
}

#[test]
fn update_scope_and_flag_contract() {
    use ii::cli::commands::update::validate_update;
    for args in [
        ["ii", "outdated", "all:"].as_slice(),
        ["ii", "update", "all:", "--refresh"].as_slice(),
        ["ii", "update", "tar:foo", "--checksum", &"a".repeat(64)].as_slice(),
        ["ii", "outdated", "lang:rust"].as_slice(),
    ] {
        assert!(Cli::try_parse_from(args).is_ok(), "{args:?}");
    }
    let mut conflicting = Cli::parse_from(["ii", "update", "--all", "foo"]).command;
    assert!(ii::cli::selectors::normalize_command(&mut conflicting).is_err());
    assert!(Cli::try_parse_from(["ii", "cleanup", "--all", "--expired"]).is_err());
    assert!(Cli::try_parse_from(["ii", "cleanup", "--all", "--git"]).is_err());
    let checksum = "a".repeat(64);
    for packages in [
        vec![],
        vec!["git:".into()],
        vec!["sys:foo".into()],
        vec!["lang:rust".into()],
        vec!["foo".into(), "bar".into()],
        vec!["ii".into()],
    ] {
        assert!(validate_update(&packages, false, false, Some(&checksum), false).is_err());
    }
    assert!(validate_update(&["tar:foo".into()], false, false, Some(&checksum), false).is_ok());
    assert!(validate_update(&["ii".into()], false, false, None, true).is_err());
}

#[test]
fn bare_invocation_parses_as_no_command() {
    let args = expand_args(["ii"]);
    let cli = Cli::parse_from(args);
    assert!(cli.command.is_none());
}

#[test]
fn bare_package_routes_to_install() {
    let args = expand_args(["ii", "ripgrep"]);
    let cli = Cli::parse_from(args);
    match cli.command.expect("install") {
        Commands::Install { packages, .. } => assert_eq!(packages, vec!["ripgrep"]),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn bare_type_prefix_routes_to_update_refresh() {
    let args = expand_args(["ii", "git:"]);
    let cli = Cli::parse_from(args);
    match cli.command.expect("update") {
        Commands::Update {
            packages, refresh, ..
        } => {
            assert_eq!(packages, vec!["git:"]);
            assert!(refresh);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn system_and_user_conflict() {
    assert!(Cli::try_parse_from(["ii", "--system", "--user", "list"]).is_err());
}

#[test]
fn dry_run_override_is_typed() {
    let cli = Cli::parse_from(["ii", "--dry-run", "list"]);
    let overrides = RuntimeOverrides::from_cli(&cli).expect("overrides");
    assert!(overrides.dry_run);
}

#[test]
fn legacy_spellings_are_rejected() {
    for args in [
        ["ii", "cross", "list"].as_slice(),
        ["ii", "ri", "curl"].as_slice(),
        ["ii", "ru"].as_slice(),
        ["ii", "version"].as_slice(),
        ["ii", "tar", "list"].as_slice(),
        ["ii", "app-config", "list"].as_slice(),
        ["ii", "--no-confirm", "list"].as_slice(),
        ["ii", "--no-parallel", "list"].as_slice(),
    ] {
        assert!(
            Cli::try_parse_from(args).is_err(),
            "expected rejection for {args:?}"
        );
    }
}

#[test]
fn canonical_query_json_flags_parse() {
    for args in [
        ["ii", "list", "--json"].as_slice(),
        ["ii", "info", "pkg", "--json"].as_slice(),
        ["ii", "status", "--json"].as_slice(),
        ["ii", "search", "q", "--json"].as_slice(),
        ["ii", "history", "--json"].as_slice(),
        ["ii", "repo", "list", "--json"].as_slice(),
        ["ii", "repo", "status", "--json"].as_slice(),
    ] {
        assert!(
            Cli::try_parse_from(args).is_ok(),
            "expected parse ok for {args:?}"
        );
    }
}

#[test]
fn tool_run_and_top_level_run_parse() {
    let cli = Cli::parse_from(["ii", "run", "firefox", "--slot", "nightly", "--background"]);
    assert!(matches!(
        cli.command,
        Some(Commands::Run {
            background: true,
            ..
        })
    ));

    let cli = Cli::parse_from(["ii", "lang", "tool", "node@20", "--", "--version"]);
    match cli.command.expect("lang") {
        Commands::Lang {
            action: ii::LanguageAction::Tool { language, args },
        } => {
            assert_eq!(language, "node@20");
            assert_eq!(args, vec!["--version"]);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn fix_locks_parses() {
    let cli = Cli::parse_from(["ii", "fix", "locks"]);
    assert!(matches!(
        cli.command,
        Some(Commands::Fix {
            action: ii::FixAction::Locks
        })
    ));

    let cli = Cli::parse_from(["ii", "--dry-run", "fix", "locks"]);
    assert!(cli.dry_run);
    assert!(matches!(
        cli.command,
        Some(Commands::Fix {
            action: ii::FixAction::Locks
        })
    ));
}

#[test]
fn exit_codes_are_stable() {
    use ii::IiError;
    assert_eq!(IiError::ValidationError("x".into()).exit_code(), 2);
    assert_eq!(IiError::PackageNotInstalled("x".into()).exit_code(), 3);
    assert_eq!(IiError::BuildFailed("x".into()).exit_code(), 4);
    assert_eq!(IiError::DownloadFailed("x".into()).exit_code(), 5);
    assert_eq!(IiError::VerificationFailed("x".into()).exit_code(), 6);
}

#[test]
fn polished_default_and_script_modes_are_distinct() {
    let home = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_ii"))
            .env("HOME", home.path())
            .env("XDG_CONFIG_HOME", home.path().join("config"))
            .env("XDG_DATA_HOME", home.path().join("data"))
            .env("XDG_CACHE_HOME", home.path().join("cache"))
            .args(["--user", "--no-auto-cleanup"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(!text.contains('\x1b'));
        text
    };
    let default = run(&["status"]);
    assert!(default.contains("0 tracked packages"));
    assert_eq!(
        default,
        run(&["--no-color", "--output-style", "polished", "status"])
    );
    assert!(run(&["--output-style", "compact", "status"]).contains("System Status"));
    assert!(run(&["--quiet", "status"]).is_empty());
    let json: serde_json::Value = serde_json::from_str(&run(&["status", "--json"])).unwrap();
    assert_eq!(json["installed_total"], 0);
    assert_eq!(
        run(&["--no-progress", "test", "--name", "test"])
            .lines()
            .count(),
        1
    );
}

#[test]
fn redirected_help_remains_plain_text() {
    for args in [vec!["--help"], vec!["status", "--help"], vec!["--version"]] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_ii"))
            .env("TERM", "xterm-256color")
            .env("TERMAGE_PROTOCOL", "halfblock")
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(!output.stdout.contains(&0x1b));
        assert!(!String::from_utf8_lossy(&output.stdout).contains('▀'));
    }
}
