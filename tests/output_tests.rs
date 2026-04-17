use clap::Parser;
use ii::app::cross_install::git::{
    parse_git_target, Architecture, AssetFormat, FormatSelector, GitAsset, GitInstallOptions,
    OperatingSystem,
};
use ii::app::slots::SlotManager;
use ii::cli::commands::cleanup::cmd_cleanup;
use ii::cli::output::{Output, OutputStyle};
use ii::cli::prompts::{Prompt, PromptBehavior};
use ii::cli::theme::{ThemeConfig, ThemeName};
use ii::core::source::PackageSource;
use ii::Cli;
use std::str::FromStr;

#[test]
fn test_install_output() {
    let mut out = Output::with_theme(ThemeConfig::default_theme());
    out.set_style(OutputStyle::Plain);
    out.set_colors(false);

    assert_eq!(
        out.format_info("Installing 2 package(s)"),
        "info: Installing 2 package(s)"
    );
    assert_eq!(
        out.format_success("Successfully installed 2 package(s)"),
        "success: Successfully installed 2 package(s)"
    );
}

#[test]
fn test_yes_flag() {
    let cli = Cli::parse_from(["ii", "-y", "install", "htop"]);
    assert!(cli.yes);

    let proceed = Prompt::new("Proceed?")
        .default_yes()
        .ask(true, false)
        .unwrap();
    assert!(proceed);
}

#[test]
fn test_theme_flag() {
    let cli = Cli::parse_from(["ii", "--theme", "dark", "search", "bat"]);
    assert_eq!(cli.theme.as_deref(), Some("dark"));

    let parsed = ThemeName::from_str(cli.theme.as_deref().unwrap()).unwrap();
    assert_eq!(parsed, ThemeName::Dark);
}

#[test]
fn test_cleanup_command() {
    let temp = tempfile::tempdir().unwrap();
    let cache_dir = temp.path().join("cache");
    std::fs::create_dir_all(cache_dir.join("downloads")).unwrap();
    std::fs::write(cache_dir.join("downloads").join("artifact.tar.gz"), b"test").unwrap();

    let mut config = ii::Config {
        cache_dir: cache_dir.clone(),
        ..Default::default()
    };
    config.cache.directory = Some(cache_dir.clone());

    cmd_cleanup(
        &config,
        true,
        false,
        false,
        false,
        false,
        PromptBehavior::new(true, true),
    )
    .unwrap();

    assert!(!cache_dir.join("downloads").join("artifact.tar.gz").exists());
}

#[test]
fn test_git_install() {
    let target = parse_git_target("git:https://github.com/sharkdp/bat").unwrap();
    assert_eq!(target.repo, "bat");
    assert_eq!(target.owner, "sharkdp");

    let selector = FormatSelector::from_options(&GitInstallOptions {
        format: Some("tar.gz".to_string()),
        arch: Some("x86_64".to_string()),
        libc: Some("gnu".to_string()),
        ..GitInstallOptions::default()
    })
    .unwrap();

    let assets = vec![
        GitAsset {
            name: "bat-v1.0.0-x86_64-unknown-linux-gnu.tar.gz".to_string(),
            download_url: "https://example.com/bat.tar.gz".to_string(),
            size: 1024,
            format: AssetFormat::TarGz,
            architecture: Some(Architecture::X86_64),
            libc: Some(ii::app::cross_install::git::Libc::Gnu),
            operating_system: Some(OperatingSystem::Linux),
        },
        GitAsset {
            name: "bat_1.0.0_amd64.deb".to_string(),
            download_url: "https://example.com/bat.deb".to_string(),
            size: 2048,
            format: AssetFormat::Deb,
            architecture: Some(Architecture::X86_64),
            libc: None,
            operating_system: Some(OperatingSystem::Linux),
        },
    ];

    let selected = selector.select_best_format(&assets).unwrap();
    assert_eq!(selected.format, AssetFormat::TarGz);
}

#[test]
fn test_slot_install() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute(
        "CREATE TABLE installed_packages (
            name TEXT NOT NULL,
            slot TEXT NOT NULL,
            source TEXT NOT NULL,
            launcher_path TEXT,
            version TEXT
        )",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO installed_packages (name, slot, source, launcher_path, version)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params!["firefox", "default", "native", "/usr/bin/firefox", "1.0.0"],
    )
    .unwrap();

    let manager = SlotManager::new(db);

    let duplicate = manager.determine_slot("firefox", &PackageSource::Native, None);
    assert!(duplicate.is_err());

    let slot = manager
        .determine_slot("firefox", &PackageSource::GitHub, Some("nightly"))
        .unwrap();
    assert_eq!(slot, "nightly");
}
