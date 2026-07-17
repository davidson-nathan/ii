//! Contract tests for package policy blocklist pre-flight.

use std::path::Path;

use ii::app::common::resolver::Resolver;
use ii::config::{Config, PackagePolicy};
use ii::core::errors::IiError;

fn config_with_policy(policy: PackagePolicy) -> Config {
    let mut config = Config::new().unwrap();
    config.policy = policy;
    config
}

#[test]
fn empty_policy_is_transparent() {
    let config = config_with_policy(PackagePolicy::default());
    assert!(config.policy.is_empty());
    assert!(config
        .policy
        .check_plan(&["vim", "curl", "git:owner/repo"], &[])
        .is_ok());
}

#[test]
fn install_plan_blocks_banned_package_before_mutation() {
    let config = config_with_policy(PackagePolicy {
        banned_packages: vec!["malware".to_string()],
        banned_paths: vec![],
    });

    let err = config
        .policy
        .check_plan(&["vim", "malware", "curl"], &[])
        .unwrap_err();

    match err {
        IiError::PolicyViolation(msg) => {
            assert!(msg.contains("malware"));
            assert!(msg.contains("banned"));
        }
        other => panic!("expected PolicyViolation, got {:?}", other),
    }
}

#[test]
fn prefix_and_slot_specs_are_normalized() {
    let config = config_with_policy(PackagePolicy {
        banned_packages: vec!["evil".to_string()],
        banned_paths: vec![],
    });

    assert!(config.policy.check_package("deb:evil").is_err());
    assert!(config.policy.check_package("rpm:evil").is_err());
    assert!(config.policy.check_package("tar:evil@2.0").is_err());
    assert!(config
        .policy
        .check_package("git:https://github.com/x/evil")
        .is_err());
    assert!(config.policy.check_package("safe").is_ok());
}

#[test]
fn banned_path_prefix_blocks_install_dir() {
    let config = config_with_policy(PackagePolicy {
        banned_packages: vec![],
        banned_paths: vec!["/opt/forbidden".into()],
    });

    assert!(config
        .policy
        .check_path(Path::new("/opt/forbidden/app"))
        .is_err());
    assert!(config
        .policy
        .check_path(Path::new("/opt/allowed/app"))
        .is_ok());
}

#[test]
fn resolver_ensure_allowed_uses_config_policy() {
    let config = config_with_policy(PackagePolicy {
        banned_packages: vec!["blocked".to_string()],
        banned_paths: vec!["/nope".into()],
    });
    let resolver = Resolver::new(&config);

    assert!(resolver.ensure_allowed("ok", None).is_ok());
    assert!(resolver.ensure_allowed("blocked", None).is_err());
    assert!(resolver
        .ensure_allowed("ok", Some(Path::new("/nope/x")))
        .is_err());
}

#[test]
fn transitive_ban_message_includes_parent() {
    let config = config_with_policy(PackagePolicy {
        banned_packages: vec!["libbad".to_string()],
        banned_paths: vec![],
    });
    let resolver = Resolver::new(&config);
    let plan = vec![
        ("app".to_string(), None),
        ("libbad".to_string(), Some("app".to_string())),
    ];
    let err = resolver.ensure_plan_allowed(&plan).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("libbad"));
    assert!(msg.contains("required by 'app'"));
}

#[test]
fn policy_loads_from_toml_table() {
    let toml = r#"
        banned_packages = ["a", "B"]
        banned_paths = ["/x"]
    "#;
    let value: toml::Value = toml::from_str(toml).unwrap();
    let policy = PackagePolicy::from_toml_table(value.as_table().unwrap()).unwrap();
    assert_eq!(policy.banned_packages, vec!["a", "B"]);
    assert!(policy.check_package("b").is_err()); // case-insensitive
    assert!(policy.check_path(Path::new("/x/y")).is_err());
}
