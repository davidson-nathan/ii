//! Contract tests: interactive service enable UX (desktop-entry style).
//!
//! Detection is package-shipped units only. Offer is a yes/no prompt; enable
//! only happens on accept (not tested with real systemctl here).

use std::fs;

use ii::app::common::service_detect::{
    detect_from_install_tree, detect_service_dependencies, is_enableable_daemon_unit,
    offer_enable_services, unit_has_install_section, unit_type_is_oneshot_or_helper,
    RequiredService, ServiceDependencyHint,
};
use ii::cli::output::Output;
use ii::cli::prompts::PromptBehavior;
use tempfile::TempDir;

fn write_unit(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, body).unwrap();
    path
}

#[test]
fn unrelated_or_missing_package_is_silent() {
    assert!(detect_service_dependencies("zz-ii-fake-package-xyz", None).is_none());
}

#[test]
fn enableable_daemon_requires_install_section_and_non_oneshot() {
    let temp = TempDir::new().unwrap();
    let daemon = write_unit(
        temp.path(),
        "app.service",
        "[Unit]\nDescription=app\n\n[Service]\nType=notify\nExecStart=/usr/bin/app\n\n[Install]\nWantedBy=multi-user.target\n",
    );
    assert!(is_enableable_daemon_unit(&daemon, "app.service"));

    let oneshot = write_unit(
        temp.path(),
        "setup.service",
        "[Unit]\nDescription=setup\n\n[Service]\nType=oneshot\nExecStart=/bin/true\n\n[Install]\nWantedBy=multi-user.target\n",
    );
    assert!(!is_enableable_daemon_unit(&oneshot, "setup.service"));
}

#[test]
fn unit_content_helpers() {
    assert!(unit_type_is_oneshot_or_helper("Type=oneshot\n"));
    assert!(!unit_type_is_oneshot_or_helper("Type=notify\n"));
    assert!(unit_has_install_section(
        "[Install]\nWantedBy=multi-user.target\n"
    ));
    assert!(!unit_has_install_section("[Service]\nType=simple\n"));
}

#[test]
fn install_tree_detection_uses_shipped_unit_files() {
    let temp = TempDir::new().unwrap();
    let systemd = temp.path().join("usr/lib/systemd/system");
    fs::create_dir_all(&systemd).unwrap();
    write_unit(
        &systemd,
        "vpn-daemon.service",
        "[Unit]\nDescription=vpn\n\n[Service]\nType=simple\nExecStart=/usr/bin/vpn\n\n[Install]\nWantedBy=multi-user.target\n",
    );

    let hint = detect_from_install_tree("vpn-client", temp.path()).unwrap();
    assert_eq!(hint.services.len(), 1);
    assert_eq!(hint.services[0].unit, "vpn-daemon.service");
}

#[test]
fn empty_offer_is_ok() {
    let out = Output::new();
    let hint = ServiceDependencyHint {
        package_name: "x".into(),
        services: vec![],
    };
    assert!(offer_enable_services(&hint, PromptBehavior::default(), &out).is_ok());
}

#[test]
fn auto_yes_attempts_enable_without_tty() {
    // With auto_yes, prompt is skipped. enable may fail if unit is fake; install must not panic.
    let out = Output::new();
    let hint = ServiceDependencyHint {
        package_name: "demo".into(),
        services: vec![RequiredService {
            unit: "zz-ii-fake-unit-xyz.service".into(),
            unit_path: None,
        }],
    };
    let behavior = PromptBehavior::new(true, false);
    // Should not panic; enable failure is a warning path
    let _ = offer_enable_services(&hint, behavior, &out);
}

#[test]
fn tree_notify_helper_silent_on_empty() {
    use ii::app::common::service_detect::notify_if_service_required_from_tree;
    let temp = TempDir::new().unwrap();
    let out = Output::new();
    notify_if_service_required_from_tree("anything", temp.path(), PromptBehavior::default(), &out);
}
