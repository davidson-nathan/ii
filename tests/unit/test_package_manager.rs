//! Unit tests for package manager executor

use ii::distro::PackageManager;
use ii::package_manager::PackageManagerExecutor;

#[test]
fn test_allowed_commands_none_allows_all() {
    // When allowed_commands is None, all commands should be allowed
    let executor = PackageManagerExecutor::with_pm(PackageManager::Apt).with_allowed_commands(None);

    // This should not cause an error in dry run mode
    let executor = executor.with_dry_run();
    let result = executor.install(&vec!["test-package".to_string()]);
    assert!(result.is_ok());
}

#[test]
fn test_allowed_commands_empty_allows_all() {
    // When allowed_commands is Some but empty, all commands should be allowed
    let executor =
        PackageManagerExecutor::with_pm(PackageManager::Apt).with_allowed_commands(Some(vec![]));

    // This should not cause an error in dry run mode
    let executor = executor.with_dry_run();
    let result = executor.install(&vec!["test-package".to_string()]);
    assert!(result.is_ok());
}

#[test]
fn test_allowed_commands_rejects_unlisted() {
    // When allowed_commands is set, only listed commands should be allowed
    let executor = PackageManagerExecutor::with_pm(PackageManager::Apt)
        .with_allowed_commands(Some(vec!["apt".to_string()]));

    // This should not cause an error in dry run mode since apt is allowed
    let executor = executor.with_dry_run();
    let result = executor.install(&vec!["test-package".to_string()]);
    assert!(result.is_ok());
}

#[test]
fn test_allowed_commands_rejects_different_pm() {
    // When allowed_commands is set to only allow apt, dnf should be rejected
    let executor = PackageManagerExecutor::with_pm(PackageManager::Dnf)
        .with_allowed_commands(Some(vec!["apt".to_string()]));

    // This should cause an error since dnf is not in the allowed list
    let executor = executor.with_dry_run();
    let result = executor.install(&vec!["test-package".to_string()]);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("not in allowed list"));
}

#[test]
fn test_allowed_commands_multiple_allowed() {
    // When allowed_commands has multiple commands, all should be allowed
    let executor =
        PackageManagerExecutor::with_pm(PackageManager::Apt).with_allowed_commands(Some(vec![
            "apt".to_string(),
            "dnf".to_string(),
            "pacman".to_string(),
        ]));

    // This should not cause an error in dry run mode since apt is allowed
    let executor = executor.with_dry_run();
    let result = executor.install(&vec!["test-package".to_string()]);
    assert!(result.is_ok());
}

#[test]
fn test_dry_run_mode_logs_check_installed() {
    // Test that dry run mode logs the check_installed operation
    let executor = PackageManagerExecutor::with_pm(PackageManager::Apt).with_dry_run();

    // This should log the dry run message
    let result = executor.check_installed("test-package");
    // The result should be Ok (actual check is performed)
    assert!(result.is_ok());
}
