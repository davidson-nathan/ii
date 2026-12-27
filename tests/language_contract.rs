//! Offline contracts for language selectors, catalog, and shell output.
use clap::Parser;
use ii::app::language::{
    catalog, environment, integrity, LanguageComponent, LanguageTarget, PackageManagerId,
};
use ii::cli::{Cli, Commands, CompletionShell, LanguageAction};
use ii::core::source::{parse_source_selector, CanonicalSource, SourceSelector};
use std::path::PathBuf;

#[test]
fn catalog_and_selectors_are_consistent() {
    for name in [
        "c",
        "c++",
        "go",
        "rust",
        "node",
        "python",
        "java",
        "dotnet",
        "csharp",
        "ruby",
        "php",
        "kotlin",
        "scala",
        "perl",
        "tulipscript",
    ] {
        let spec = catalog::find(name).unwrap();
        assert!(!spec.providers.is_empty());
        assert!(!spec.description.is_empty());
        for manager in spec.managers {
            let target = LanguageTarget::parse(&format!("{name}:{}", manager.as_str())).unwrap();
            assert_eq!(target.component, LanguageComponent::PackageManager);
            assert_eq!(target.package_manager, Some(*manager));
        }
    }
    assert_eq!(
        LanguageTarget::parse("node:pnpm").unwrap().package_manager,
        Some(PackageManagerId::Pnpm)
    );
    assert_eq!(
        parse_source_selector("lang:"),
        Some(SourceSelector::SourceOnly(CanonicalSource::Language))
    );
    assert_eq!(
        parse_source_selector("lang:go@1.24.5"),
        Some(SourceSelector::Package {
            source: CanonicalSource::Language,
            name: "go@1.24.5".into()
        })
    );
}

#[test]
fn command_examples_parse_without_io() {
    for args in [
        vec!["ii", "lang", "install", "go", "--version", "1.24.5"],
        vec!["ii", "lang", "install", "rust", "--channel", "stable"],
        vec!["ii", "lang", "install", "rust", "--toolchain", "1.85.0"],
        vec![
            "ii",
            "lang",
            "install",
            "node",
            "--version",
            "22",
            "--package-manager",
            "pnpm",
        ],
        vec![
            "ii",
            "lang",
            "install",
            "tulipscript",
            "--version",
            "0.8.0",
            "--garden",
        ],
        vec!["ii", "lang", "remove", "go@1.24.5"],
        vec!["ii", "lang", "update", "go"],
        vec!["ii", "lang", "default", "go", "1.24.5"],
        vec!["ii", "lang", "tool", "node", "--", "npm", "install"],
        vec!["ii", "install", "lang:go:toolchain"],
    ] {
        Cli::try_parse_from(&args).unwrap_or_else(|e| panic!("{args:?}: {e}"));
    }
    assert!(Cli::try_parse_from(["ii", "tool", "list"]).is_err());
    let cli = Cli::parse_from(["ii", "lang", "info", "go", "--json"]);
    let command = cli.command.unwrap();
    assert!(!command.mutates_state());
    assert!(matches!(
        command,
        Commands::Lang {
            action: LanguageAction::Info { json: true, .. }
        }
    ));
}

#[test]
fn official_urls_and_shell_output_are_scoped() {
    let spec = catalog::find("go").unwrap();
    assert!(integrity::official_url("https://go.dev/dl/go.tar.gz", spec).is_ok());
    for url in [
        "http://go.dev/dl/a",
        "https://go.dev.evil.test/a",
        "https://user@go.dev/a",
        "file:///tmp/a",
    ] {
        assert!(integrity::official_url(url, spec).is_err());
    }
    let paths = [PathBuf::from("/tmp/a b/bin")];
    assert!(environment::shell_init(CompletionShell::Bash, &paths)
        .contains("export PATH='/tmp/a b/bin'"));
    assert!(environment::shell_init(CompletionShell::Fish, &paths).contains("set -gx PATH"));
}
