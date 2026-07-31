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
fn update_and_upgrade_commands_propagate_assume_yes() {
    let cases = [
        (
            PackageManager::Apt,
            vec!["apt-get", "-y", "update"],
            vec!["apt-get", "-y", "upgrade"],
        ),
        (
            PackageManager::Dnf,
            vec!["dnf", "-y", "update"],
            vec!["dnf", "-y", "upgrade"],
        ),
        (
            PackageManager::Pacman,
            vec!["pacman", "-Syu", "--noconfirm"],
            vec!["pacman", "-Su", "--noconfirm"],
        ),
        (
            PackageManager::Zypper,
            vec!["zypper", "-y", "update"],
            vec!["zypper", "-y", "update"],
        ),
        (
            PackageManager::Apk,
            vec!["apk", "update"],
            vec!["apk", "upgrade"],
        ),
    ];
    for (pm, update, upgrade) in cases {
        assert_eq!(pm.update_command(true), update, "update for {pm:?}");
        assert_eq!(pm.upgrade_command(true), upgrade, "upgrade for {pm:?}");
        assert!(!pm
            .update_command(false)
            .iter()
            .any(|arg| arg == "-y" || arg == "--noconfirm"));
    }
}

#[test]
fn targeted_update_capability_and_commands_are_explicit() {
    for pm in [
        PackageManager::Apt,
        PackageManager::Dnf,
        PackageManager::Zypper,
        PackageManager::Apk,
    ] {
        assert!(pm.supports_targeted_update(), "{pm:?}");
        assert!(pm.update_package_command("vim", true).is_some(), "{pm:?}");
    }
    assert!(!PackageManager::Pacman.supports_targeted_update());
    assert!(PackageManager::Pacman
        .update_package_command("vim", true)
        .is_none());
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

#[test]
fn keyring_only_install_command_matches_expected_vector() {
    let cmd = PackageManager::Pacman
        .keyring_only_install_command(&["archlinux-keyring"], false)
        .expect("keyring-only install for pacman");
    assert_eq!(cmd, vec!["pacman", "-S", "--needed", "archlinux-keyring"]);
}

#[test]
fn pacman_install_upgrades_keyring_only_when_pending() {
    use ii::backends::native::PackageManagerExecutor;
    use ii::config::Config;
    use ii::traits::RecordingCommandExecutor;
    use std::sync::Arc;

    // Precheck (-Qu) reports keyring needs upgrade; install should apply it first.
    let recorder = Arc::new(RecordingCommandExecutor::with_captures([
        "archlinux-keyring 20240101-1 -> 20240201-1\nvim 9.0-1 -> 9.1-1\n",
    ]));
    let config = Config::default();
    let pm = PackageManagerExecutor::with_pm(PackageManager::Pacman, &config)
        .with_executor(recorder.clone());

    let packages = vec!["htop".to_string()];

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        pm.install(&packages).await.expect("install");
    });

    let calls = recorder.calls();
    assert_eq!(
        calls,
        vec![
            ("pacman".to_string(), vec!["-Qu".to_string()]),
            (
                "pacman".to_string(),
                vec![
                    "-S".to_string(),
                    "--needed".to_string(),
                    "archlinux-keyring".to_string()
                ]
            ),
            (
                "pacman".to_string(),
                vec!["-S".to_string(), "htop".to_string()]
            ),
        ],
        "expected -Qu, keyring-only, then user install"
    );
}

#[test]
fn pacman_install_skips_keyring_when_not_pending() {
    use ii::backends::native::PackageManagerExecutor;
    use ii::config::Config;
    use ii::traits::RecordingCommandExecutor;
    use std::sync::Arc;

    // -Qu shows no keyring upgrades (or empty).
    let recorder = Arc::new(RecordingCommandExecutor::with_captures([
        "vim 9.0-1 -> 9.1-1\n",
    ]));
    let config = Config::default();
    let pm = PackageManagerExecutor::with_pm(PackageManager::Pacman, &config)
        .with_executor(recorder.clone());

    let packages = vec!["vim".to_string(), "htop".to_string()];

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        pm.install(&packages).await.expect("install");
    });

    let calls = recorder.calls();
    assert_eq!(
        calls,
        vec![
            ("pacman".to_string(), vec!["-Qu".to_string()]),
            (
                "pacman".to_string(),
                vec!["-S".to_string(), "vim".to_string(), "htop".to_string()]
            ),
        ],
        "expected precheck then single user install, got {calls:?}"
    );
}

#[test]
fn pacman_update_applies_keyring_only_when_pending_then_upgrades() {
    use ii::backends::native::PackageManagerExecutor;
    use ii::config::Config;
    use ii::traits::RecordingCommandExecutor;
    use std::sync::Arc;

    let recorder = Arc::new(RecordingCommandExecutor::with_captures([
        "linux 6.1-1 -> 6.2-1\narchlinux-keyring 2024-1 -> 2025-1\n",
    ]));
    let config = Config::default();
    let pm = PackageManagerExecutor::with_pm(PackageManager::Pacman, &config)
        .with_executor(recorder.clone());

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        pm.update().await.expect("update");
    });

    let calls = recorder.calls();
    assert_eq!(
        calls,
        vec![
            ("pacman".to_string(), vec!["-Sy".to_string()]),
            ("pacman".to_string(), vec!["-Qu".to_string()]),
            (
                "pacman".to_string(),
                vec![
                    "-S".to_string(),
                    "--needed".to_string(),
                    "archlinux-keyring".to_string()
                ]
            ),
            ("pacman".to_string(), vec!["-Su".to_string()]),
        ],
        "expected sync, precheck, keyring-only, then -Su"
    );
}

#[test]
fn pacman_update_skips_keyring_when_not_pending() {
    use ii::backends::native::PackageManagerExecutor;
    use ii::config::Config;
    use ii::traits::RecordingCommandExecutor;
    use std::sync::Arc;

    let recorder = Arc::new(RecordingCommandExecutor::with_captures([
        "linux 6.1-1 -> 6.2-1\n",
    ]));
    let config = Config::default();
    let pm = PackageManagerExecutor::with_pm(PackageManager::Pacman, &config)
        .with_executor(recorder.clone());

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        pm.update().await.expect("update");
    });

    let calls = recorder.calls();
    assert_eq!(
        calls,
        vec![
            ("pacman".to_string(), vec!["-Sy".to_string()]),
            ("pacman".to_string(), vec!["-Qu".to_string()]),
            ("pacman".to_string(), vec!["-Su".to_string()]),
        ],
        "expected sync, precheck, then -Su without keyring step"
    );
}

#[test]
fn non_pacman_update_does_not_run_keyring_precheck() {
    use ii::backends::native::PackageManagerExecutor;
    use ii::config::Config;
    use ii::traits::RecordingCommandExecutor;
    use std::sync::Arc;

    let recorder = Arc::new(RecordingCommandExecutor::new());
    let config = Config::default();
    let pm = PackageManagerExecutor::with_pm(PackageManager::Apt, &config)
        .with_executor(recorder.clone());

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        pm.update().await.expect("update");
    });

    let calls = recorder.calls();
    assert_eq!(
        calls.len(),
        1,
        "apt should not keyring-precheck, got {calls:?}"
    );
    assert_eq!(
        calls[0],
        ("apt-get".to_string(), vec!["update".to_string()])
    );
}
