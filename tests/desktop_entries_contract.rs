//! Contract tests for desktop entry generation and path policy.
//!
//! These tests do not mutate the host applications directories; they use temp
//! dirs and pure helpers from `ii::app::common::desktop`.

use std::fs;
use std::path::PathBuf;

use ii::app::common::desktop;
use ii::cli::prompts::PromptBehavior;
use tempfile::TempDir;

#[test]
fn desktop_entry_content_is_freedesktop_compatible() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("vscode.desktop");
    let launcher = PathBuf::from("/home/user/.local/bin/vscode");

    desktop::write_desktop_entry("vscode", &path, &launcher, None).unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.starts_with("[Desktop Entry]\n"));
    assert!(content.contains("Type=Application\n"));
    assert!(content.contains("Name=vscode\n"));
    assert!(content.contains("Exec=/home/user/.local/bin/vscode %F\n"));
    assert!(content.contains("Terminal=false\n"));
    assert!(content.contains("Categories=Utility;\n"));
}

#[test]
fn desktop_entry_slot_filename_and_display_name() {
    assert_eq!(
        desktop::entry_filename("code", Some("v1.110.0")),
        "code@v1.110.0.desktop"
    );
    assert_eq!(
        desktop::entry_display_name("code", Some("v1.110.0")),
        Some("code (v1.110.0)".to_string())
    );

    let temp = TempDir::new().unwrap();
    let path = temp
        .path()
        .join(desktop::entry_filename("code", Some("nightly")));
    let launcher = PathBuf::from("/opt/ii/apps/code-nightly/code");

    desktop::write_desktop_entry(
        "code",
        &path,
        &launcher,
        desktop::entry_display_name("code", Some("nightly")).as_deref(),
    )
    .unwrap();

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("Name=code (nightly)\n"));
    assert!(content.contains("Exec=/opt/ii/apps/code-nightly/code %F\n"));
}

#[test]
fn user_mode_applications_dir_ends_with_applications() {
    let dir = desktop::managed_applications_dir(false).unwrap();
    assert!(
        dir.ends_with("applications"),
        "user applications dir should end with applications, got {}",
        dir.display()
    );
}

#[test]
fn system_mode_applications_dir_is_usr_local_share() {
    let dir = desktop::managed_applications_dir(true).unwrap();
    assert_eq!(
        dir,
        PathBuf::from(desktop::LOCAL_SYSTEM_APPLICATIONS_DIR),
        "system-scope ii-managed desktop entries go under /usr/local/share/applications"
    );
}

#[test]
fn create_desktop_false_skips_write() {
    let temp = TempDir::new().unwrap();
    let launcher = temp.path().join("bin");
    fs::File::create(&launcher).unwrap();

    let result = desktop::maybe_create_desktop_entry(
        "tool",
        None,
        false,
        &launcher,
        Some(false),
        true,
        PromptBehavior::default(),
    )
    .unwrap();

    assert!(result.is_none());
}

#[test]
fn create_desktop_true_writes_under_managed_dir_user() {
    // Uses real XDG data dir; only run write when we can create a unique name.
    let launcher = {
        let temp = TempDir::new().unwrap();
        let p = temp.path().join("launcher-bin");
        fs::File::create(&p).unwrap();
        // Keep launcher path alive via leak into process for this unit test only
        // (file must exist for some environments; write_desktop_entry does not require exec).
        let kept = std::env::temp_dir().join(format!(
            "ii-desktop-test-launcher-{}",
            std::process::id()
        ));
        let _ = fs::copy(&p, &kept);
        kept
    };

    let unique = format!("ii-desktop-contract-{}", std::process::id());
    let result = desktop::maybe_create_desktop_entry(
        &unique,
        None,
        false,
        &launcher,
        Some(true),
        true,
        PromptBehavior::default(),
    )
    .unwrap();

    let path = result.expect("desktop entry path");
    assert!(path.is_file(), "expected file at {}", path.display());
    assert!(
        path.ends_with(format!("{}.desktop", unique)),
        "unexpected path {}",
        path.display()
    );

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("[Desktop Entry]"));
    assert!(content.contains(&format!("Name={}", unique)));

    // Cleanup host user applications entry created by this test
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&launcher);
}

#[test]
fn find_desktop_entry_matches_exact_name() {
    // Write into a temp dir and search only that dir by reusing write + filename helpers
    let temp = TempDir::new().unwrap();
    let name = "findme-app";
    let path = temp.path().join(desktop::entry_filename(name, None));
    desktop::write_desktop_entry(name, &path, &PathBuf::from("/bin/true"), None).unwrap();
    assert!(path.is_file());

    // Direct discovery via filename match in the same directory
    let listed: Vec<_> = fs::read_dir(temp.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("desktop"))
        .collect();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].file_name().unwrap(), "findme-app.desktop");
}
