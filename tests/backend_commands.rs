//! Contract tests for native package-manager command construction.
//!
//! These tests verify ii-owned command vectors without executing package managers.

use ii::backends::native::detect::PackageManager;

#[test]
fn install_and_remove_commands_interactive_by_default() {
    let packages = ["hello", "cowsay"];
    let cases: &[(PackageManager, &[&str], &[&str])] = &[
        (
            PackageManager::Apt,
            &["apt-get", "install", "hello", "cowsay"],
            &["apt-get", "remove", "hello", "cowsay"],
        ),
        (
            PackageManager::Pacman,
            &["pacman", "-S", "hello", "cowsay"],
            &["pacman", "-R", "hello", "cowsay"],
        ),
        (
            PackageManager::Dnf,
            &["dnf", "install", "hello", "cowsay"],
            &["dnf", "remove", "hello", "cowsay"],
        ),
        (
            PackageManager::Zypper,
            &["zypper", "install", "hello", "cowsay"],
            &["zypper", "remove", "hello", "cowsay"],
        ),
        (
            PackageManager::Apk,
            &["apk", "add", "hello", "cowsay"],
            &["apk", "del", "hello", "cowsay"],
        ),
    ];

    for (pm, install_expected, remove_expected) in cases {
        let install = pm.install_command(&packages, false);
        let remove = pm.remove_command(&packages, false);
        assert_eq!(
            install,
            install_expected
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            "install for {:?}",
            pm
        );
        assert_eq!(
            remove,
            remove_expected
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            "remove for {:?}",
            pm
        );
        assert!(!install.iter().any(|a| a == "-y" || a == "--noconfirm"));
        assert!(!remove.iter().any(|a| a == "-y" || a == "--noconfirm"));
    }
}

#[test]
fn install_and_remove_commands_noninteractive_with_assume_yes() {
    let packages = ["vim", "htop"];
    assert_eq!(
        PackageManager::Dnf.install_command(&packages, true),
        vec!["dnf", "-y", "install", "vim", "htop"]
    );
    assert_eq!(
        PackageManager::Dnf.remove_command(&packages, true),
        vec!["dnf", "-y", "remove", "vim", "htop"]
    );
    assert_eq!(
        PackageManager::Pacman.install_command(&packages, true),
        vec!["pacman", "-S", "--noconfirm", "vim", "htop"]
    );
    assert_eq!(
        PackageManager::Apt.install_command(&packages, true),
        vec!["apt-get", "-y", "install", "vim", "htop"]
    );
}

#[test]
fn recording_executor_captures_vectors_without_running_host_commands() {
    use ii::traits::{CommandExecutor, RecordingCommandExecutor};
    let executor = RecordingCommandExecutor::new();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        executor
            .execute("apt-get", &["install", "hello"])
            .await
            .expect("record");
        executor
            .execute_capture("pacman", &["-R", "hello"])
            .await
            .expect("record capture");
    });
    executor.assert_received("apt-get", &["install", "hello"]);
    executor.assert_received("pacman", &["-R", "hello"]);
    assert_eq!(executor.calls().len(), 2);
}
