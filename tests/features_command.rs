use serde_json::Value;
use std::process::Command;

#[test]
fn features_reports_scopes_and_build_flags_without_creating_state() {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ii"))
        .args(["features", "--json", "--user"])
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .env("II_DATABASE_PATH", home.path().join("ii.db"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data: Value = serde_json::from_slice(&output.stdout).unwrap();
    let scopes = data["scopes"].as_array().unwrap();
    let native = scopes
        .iter()
        .find(|row| row["name"] == "Native packages")
        .unwrap();
    assert_eq!(native["user"], "unavailable");
    assert_eq!(native["system"], "root_required");
    assert_eq!(
        native["availability"],
        if data["running_as_root"] == true {
            "needs_system_scope"
        } else {
            "needs_sudo"
        }
    );
    let flatpak = scopes.iter().find(|row| row["name"] == "Flatpak").unwrap();
    assert_eq!(flatpak["user"], "supported");
    assert_eq!(flatpak["availability"], "available");
    let features = data["build_features"].as_array().unwrap();
    assert!(features.iter().all(|row| row["enabled"] == true));
    assert_eq!(
        features.iter().any(|row| row["name"] == "cli"),
        cfg!(feature = "cli")
    );
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[test]
fn features_prints_a_readable_matrix() {
    let output = Command::new(env!("CARGO_BIN_EXE_ii"))
        .args(["features", "--user", "--no-color"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Feature availability"));
    assert!(text.contains("User local"));
    assert!(text.contains("Native packages"));
    assert!(text.contains("Unavailable ("));
    assert!(text.contains("Available"));
    assert!(!text.contains("Compiled features"));
    assert!(!text.contains("Session"));
    assert!(!text.contains("Disabled"));
    assert!(!text.contains('\x1b'));
    let lines: Vec<_> = text
        .lines()
        .filter(|line| line.starts_with(['┌', '├', '│', '└']))
        .collect();
    assert!(lines.iter().all(|line| line.chars().count() == 51));
}
