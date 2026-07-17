//! Forward-compatibility contract: unknown enum values degrade gracefully.

use ii::core::dal::package_repository::PackageRepository;
use ii::core::models::{Package, SourceType};
use tempfile::TempDir;

#[test]
fn unknown_source_type_reads_as_unknown_variant() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();

    // Insert a not-yet-registered source_type directly via SQL (newer ii write).
    conn.execute(
        "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        rusqlite::params![
            "future-pkg",
            "0.1.0",
            "future-distro",
            "future-distro",
            "user",
            "default",
            "/opt/future",
            "installed"
        ],
    )
    .unwrap();

    let repo = PackageRepository::new(&conn);
    let got = repo
        .get_by_identity("future-pkg", "future-distro", "future-distro", "default")
        .unwrap()
        .expect("package row must be readable");

    assert_eq!(
        got.source_type,
        SourceType::Unknown("future-distro".to_string())
    );
    assert_eq!(got.source_type.as_str(), "future-distro");
    assert_eq!(got.name, "future-pkg");
}

#[test]
fn unknown_source_type_round_trips_string() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();

    conn.execute(
        "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
         VALUES ('x', '1', 'brand-new-source', 'brand-new-source', 'manual', 'default', '/x', 'installed')",
        [],
    )
    .unwrap();

    let repo = PackageRepository::new(&conn);
    let packages = repo.list_installed().unwrap();
    let pkg = packages.iter().find(|p| p.name == "x").unwrap();
    match &pkg.source_type {
        SourceType::Unknown(s) => assert_eq!(s, "brand-new-source"),
        other => panic!("expected Unknown, got {:?}", other),
    }
}

#[test]
fn write_path_rejects_unknown_source_type_via_registry() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();
    let repo = PackageRepository::new(&conn);

    let package = Package::new(
        "bad".to_string(),
        "1".to_string(),
        SourceType::Unknown("not-a-real-source".to_string()),
        "x".to_string(),
        "/opt/bad".to_string(),
    );
    let err = repo.insert(&package).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("source_type") || msg.contains("Validation"),
        "unexpected error: {}",
        msg
    );
}
