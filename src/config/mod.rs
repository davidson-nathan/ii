//! Configuration management for ii.
//!
//! Types live in [`types`], filesystem path policy in [`paths`],
//! and TOML/file/environment loading in [`loading`].

mod loading;
mod paths;
mod policy;
mod types;

pub use policy::{package_name_candidates, PackagePolicy};
pub use types::{Config, ConfigMode, RepoConfig, RepoType};
pub mod validation;

#[cfg(test)]
mod tests {
    use super::{Config, ConfigMode, RepoConfig, RepoType};
    use crate::cli::{output::OutputStyle, theme::ThemeName};
    use crate::core::cache::{parse_duration, parse_size};
    use crate::infra::loading_animations::LoadingAnimation;
    use crate::infra::progress::{SpinnerTheme, SpinnerType};
    use std::path::Path;
    use std::sync::Mutex;

    fn init_env_lock() -> Mutex<()> {
        Mutex::new(())
    }

    static ENV_LOCK: crate::infra::sync::Lazy<Mutex<()>> =
        crate::infra::sync::Lazy::new(init_env_lock);

    fn make_test_config(base: &std::path::Path) -> Config {
        let root = base.join("config/ii");
        let cache = base.join("cache/ii");
        let data = base.join("data/ii");

        Config {
            root_dir: root.clone(),
            repos_dir: root.join("repos.d"),
            apps_dir: root.join("apps.d"),
            system_dir: base.join("system.d"),
            user_dir: root.join("user.d"),
            cache_dir: cache.clone(),
            cache: crate::core::cache::CacheConfig {
                directory: Some(cache),
                ..crate::core::cache::CacheConfig::default()
            },
            keyrings_dir: root.join("keyrings"),
            db_path: data.join("ii.db"),
            log_path: root.join("ii.log"),
            build_root: root.join("build"),
            journal_dir: data.join("journal"),
            loading_animation: LoadingAnimation::MovingDots,
            spinner_theme: SpinnerTheme::Ocean,
            theme: ThemeName::Default,
            output_style: OutputStyle::Polished,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode: ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
            policy: crate::config::PackagePolicy::default(),
            verification: Default::default(),
        }
    }

    #[test]
    fn repo_config_round_trip_preserves_deb_key_settings() {
        let repo = RepoConfig::new(
            "deb-keyed".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: Some("https://example.com/keys/deb.asc".to_string()),
            },
            "https://example.com/debian".to_string(),
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("deb-keyed", &repo.to_toml()).unwrap();

        assert_eq!(parsed.name, "deb-keyed");
        assert_eq!(parsed.url, "https://example.com/debian");
        assert_eq!(parsed.enabled, repo.enabled);
        assert_eq!(
            parsed.repo_type,
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: Some("https://example.com/keys/deb.asc".to_string()),
            }
        );
    }

    #[test]
    fn repo_config_round_trip_preserves_rpm_key_settings() {
        let repo = RepoConfig::new(
            "rpm-keyed".to_string(),
            RepoType::Rpm {
                key_url: Some("https://example.com/keys/rpm.asc".to_string()),
            },
            "https://example.com/rpm".to_string(),
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("rpm-keyed", &repo.to_toml()).unwrap();

        assert_eq!(
            parsed.repo_type,
            RepoType::Rpm {
                key_url: Some("https://example.com/keys/rpm.asc".to_string()),
            }
        );
    }

    #[test]
    fn repo_config_to_toml_string_round_trip_keeps_url_at_root() {
        // Regression: url/enabled written after [rpm] were parsed into the
        // [rpm] table, causing "Missing URL" on load/sync/enable.
        let repo = RepoConfig::new(
            "mullvad".to_string(),
            RepoType::Rpm {
                key_url: Some("https://repository.mullvad.net/rpm/mullvad-keyring.asc".to_string()),
            },
            "https://repository.mullvad.net/rpm/stable/x86_64/".to_string(),
        )
        .unwrap();

        let content = repo.to_toml_string();
        // url must appear before any [section] header
        let url_pos = content.find("url = ").expect("url field");
        let section_pos = content.find("[rpm]").expect("[rpm] section");
        assert!(
            url_pos < section_pos,
            "url must be a root key before [rpm], got:\n{}",
            content
        );

        let value: toml::Value = toml::from_str(&content).unwrap();
        let parsed = RepoConfig::from_toml("mullvad", &value).unwrap();
        assert_eq!(parsed.url, repo.url);
        assert!(parsed.enabled);
        assert_eq!(
            parsed.repo_type,
            RepoType::Rpm {
                key_url: Some("https://repository.mullvad.net/rpm/mullvad-keyring.asc".to_string()),
            }
        );
    }

    #[test]
    fn repo_config_round_trip_preserves_tarball_install_shape() {
        let repo = RepoConfig::new(
            "tar-tools".to_string(),
            RepoType::Tarball {
                archive_type: "tar.xz".to_string(),
                install_path: "/opt/ii/apps".to_string(),
            },
            "https://example.com/tarballs".to_string(),
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("tar-tools", &repo.to_toml()).unwrap();

        assert_eq!(
            parsed.repo_type,
            RepoType::Tarball {
                archive_type: "tar.xz".to_string(),
                install_path: "/opt/ii/apps".to_string(),
            }
        );
    }

    #[test]
    fn repo_config_rejects_insecure_repo_urls_for_all_cross_repo_types() {
        let deb_err = RepoConfig::new(
            "deb-insecure".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "http://example.com/debian".to_string(),
        )
        .unwrap_err();
        assert!(deb_err.to_string().contains("HTTPS"));

        let rpm_err = RepoConfig::new(
            "rpm-insecure".to_string(),
            RepoType::Rpm { key_url: None },
            "http://example.com/rpm".to_string(),
        )
        .unwrap_err();
        assert!(rpm_err.to_string().contains("HTTPS"));

        let tar_err = RepoConfig::new(
            "tar-insecure".to_string(),
            RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/opt".to_string(),
            },
            "http://example.com/tarballs".to_string(),
        )
        .unwrap_err();
        assert!(tar_err.to_string().contains("HTTPS"));
    }

    #[test]
    fn repo_config_from_toml_rejects_invalid_names() {
        let value = toml::from_str::<toml::Value>(
            r#"
url = "https://example.com/rpm"
[rpm]
type = "rpm"
"#,
        )
        .unwrap();

        let err = RepoConfig::from_toml("bad/name", &value).unwrap_err();
        assert!(err.to_string().contains("invalid characters"));
    }

    #[test]
    fn repo_config_from_toml_requires_url() {
        let value = toml::from_str::<toml::Value>(
            r#"
[rpm]
type = "rpm"
"#,
        )
        .unwrap();

        let err = RepoConfig::from_toml("rpm-missing-url", &value).unwrap_err();
        assert!(err.to_string().contains("Missing URL"));
    }

    #[test]
    fn repo_config_from_toml_defaults_tarball_shape_when_optional_fields_are_missing() {
        let value = toml::from_str::<toml::Value>(
            r#"
url = "https://example.com/tarballs"
[tarball]
type = "tarball"
"#,
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("tar-defaults", &value).unwrap();

        assert_eq!(
            parsed.repo_type,
            RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/usr/local".to_string(),
            }
        );
    }

    #[test]
    fn config_modes_use_expected_root_paths() {
        let user = Config::with_mode(ConfigMode::User).unwrap();
        assert_eq!(user.mode, ConfigMode::User);
        assert!(user.root_dir.ends_with("ii"));
        assert!(user.repos_dir.ends_with("repos.d"));
        assert!(user.keyrings_dir.ends_with("keyrings"));
        assert!(user.db_path.ends_with("ii.db"));

        let system = Config::with_mode(ConfigMode::System).unwrap();
        assert_eq!(system.mode, ConfigMode::System);
        assert_eq!(system.root_dir, Path::new("/etc/ii"));
        assert_eq!(system.cache_dir, Path::new("/var/cache/ii"));
        assert_eq!(system.keyrings_dir, Path::new("/etc/ii/keyrings"));
    }

    #[test]
    fn ensure_directories_creates_user_mode_structure() {
        let temp = tempfile::tempdir().unwrap();
        let config = make_test_config(temp.path());

        config.ensure_directories().unwrap();

        assert!(config.root_dir.exists());
        assert!(config.repos_dir.exists());
        assert!(config.apps_dir.exists());
        assert!(config.user_dir.exists());
        assert!(config.keyrings_dir.exists());
        assert!(config.build_root.exists());
        assert!(config.journal_dir.exists());
        assert!(config.db_path.parent().unwrap().exists());
    }

    #[test]
    fn spinner_options_reflect_runtime_config_values() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.set_loading_animation(LoadingAnimation::Typing);
        config.set_spinner_theme(SpinnerTheme::Ember);
        config.set_spinner_min_message_interval_ms(275);

        let options = config.spinner_options();

        assert!(matches!(options.spinner_type, SpinnerType::Typing));
        assert!(matches!(options.theme, SpinnerTheme::Ember));
        assert_eq!(
            options.min_message_interval,
            std::time::Duration::from_millis(275)
        );
    }

    #[test]
    fn save_and_load_main_config_round_trips_runtime_settings() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();
        config.set_loading_animation(LoadingAnimation::Typing);
        config.set_spinner_theme(SpinnerTheme::Mono);
        config.set_theme(ThemeName::Light);
        config.set_output_style(OutputStyle::Compact);
        config.set_spinner_min_message_interval_ms(900);
        config.set_dry_run(true);
        config.worker_user = "ii-worker".to_string();
        config.git_format_preference = Some("tar.gz".to_string());
        config.cache.directory = Some(temp.path().join("custom-cache"));
        config.cache.download_ttl = parse_duration("2d").unwrap();
        config.cache.git_metadata_ttl = parse_duration("2h").unwrap();
        config.cache.repo_metadata_ttl = parse_duration("4h").unwrap();
        config.cache.auto_cleanup = false;
        config.cache.auto_cleanup_threshold = parse_size("600MB").unwrap();
        config.cache.max_cache_size = parse_size("3GB").unwrap();
        config.sync_cache_dir();

        config.save_main_config().unwrap();

        let mut loaded = make_test_config(temp.path());
        loaded.load_main_config().unwrap();

        assert_eq!(loaded.loading_animation(), LoadingAnimation::Typing);
        assert!(matches!(loaded.spinner_theme(), SpinnerTheme::Mono));
        assert_eq!(loaded.theme(), ThemeName::Light);
        assert_eq!(loaded.output_style(), OutputStyle::Compact);
        assert_eq!(loaded.spinner_min_message_interval_ms(), 900);
        assert!(loaded.dry_run());
        assert_eq!(loaded.worker_user, "ii-worker");
        assert_eq!(loaded.git_format_preference(), Some("tar.gz"));
        assert_eq!(loaded.cache.download_ttl, parse_duration("2d").unwrap());
        assert_eq!(loaded.cache.git_metadata_ttl, parse_duration("2h").unwrap());
        assert_eq!(
            loaded.cache.repo_metadata_ttl,
            parse_duration("4h").unwrap()
        );
        assert!(!loaded.cache.auto_cleanup);
        assert_eq!(
            loaded.cache.auto_cleanup_threshold,
            parse_size("600MB").unwrap()
        );
        assert_eq!(loaded.cache.max_cache_size, parse_size("3GB").unwrap());
        assert!(loaded.cache_dir.ends_with("custom-cache"));
    }

    #[test]
    fn load_main_config_ignores_invalid_runtime_values_and_clamps_interval() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("ii.conf"),
            r#"
loading_animation = "not-real"
dry_run = true
worker_user = "worker-a"

[spinner]
theme = "also-invalid"
min_message_interval_ms = 5
"#,
        )
        .unwrap();

        config.load_main_config().unwrap();

        assert_eq!(config.loading_animation(), LoadingAnimation::MovingDots);
        assert!(matches!(config.spinner_theme(), SpinnerTheme::Ocean));
        assert_eq!(config.spinner_min_message_interval_ms(), 50);
        assert!(config.dry_run());
        assert_eq!(config.worker_user, "worker-a");
    }

    #[test]
    fn output_style_config_accepts_default_alias_and_rejects_invalid_values() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("ii.conf"),
            r#"
[output]
style = "default"
"#,
        )
        .unwrap();
        config.load_main_config().unwrap();
        assert_eq!(config.output_style(), OutputStyle::Polished);

        std::fs::write(
            config.root_dir.join("ii.conf"),
            r#"
[output]
style = "minimal"
"#,
        )
        .unwrap();
        let error = config.load_main_config().unwrap_err();
        assert!(error.to_string().contains("Invalid [output].style"));
        assert!(error.to_string().contains("polished' or 'compact"));

        std::fs::write(
            config.root_dir.join("ii.conf"),
            r#"
[output]
style = 1
"#,
        )
        .unwrap();
        let error = config.load_main_config().unwrap_err();
        assert!(error.to_string().contains("expected a string"));
    }

    #[test]
    fn cli_output_style_overrides_loaded_config_style() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.set_output_style(OutputStyle::Compact);

        config.apply_output_style_cli_override(Some(OutputStyle::Polished));

        assert_eq!(config.output_style(), OutputStyle::Polished);
    }

    #[test]
    fn load_theme_from_config_toml() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("config.toml"),
            r#"
[theme]
name = "dark"
"#,
        )
        .unwrap();

        config.load_main_config().unwrap();
        assert_eq!(config.theme(), ThemeName::Dark);
    }

    #[test]
    fn config_file_theme_overrides_env_theme() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("II_THEME", "monochrome");

        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("config.toml"),
            r#"
[theme]
name = "light"
"#,
        )
        .unwrap();

        config.load_main_config().unwrap();
        assert_eq!(config.theme(), ThemeName::Light);

        std::env::remove_var("II_THEME");
    }

    #[test]
    fn cache_env_overrides_are_applied() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("II_CACHE_DIR", "/tmp/ii-cache-override");
        std::env::set_var("II_CACHE_DOWNLOAD_TTL", "3d");
        std::env::set_var("II_CACHE_AUTO_CLEANUP", "false");
        std::env::set_var("II_CACHE_AUTO_CLEANUP_THRESHOLD", "700MB");

        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.apply_cache_env_overrides().unwrap();

        assert_eq!(config.cache_dir, Path::new("/tmp/ii-cache-override"));
        assert_eq!(config.cache.download_ttl, parse_duration("3d").unwrap());
        assert!(!config.cache.auto_cleanup);
        assert_eq!(
            config.cache.auto_cleanup_threshold,
            parse_size("700MB").unwrap()
        );

        std::env::remove_var("II_CACHE_DIR");
        std::env::remove_var("II_CACHE_DOWNLOAD_TTL");
        std::env::remove_var("II_CACHE_AUTO_CLEANUP");
        std::env::remove_var("II_CACHE_AUTO_CLEANUP_THRESHOLD");
    }
}
