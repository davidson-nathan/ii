//! Extra-column round-trip contract tests for domain tables.

use ii::core::dal::package_repository::PackageRepository;
use ii::core::dal::repository::RepositoryManager;
use ii::core::models::{Package, PackageExtra, RepositoryExtra, SourceType};
use tempfile::TempDir;

#[test]
fn packages_extra_round_trip() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();
    let repo = PackageRepository::new(&conn);

    let mut package = Package::new(
        "extra-pkg".to_string(),
        "1.0.0".to_string(),
        SourceType::Native,
        "main".to_string(),
        "/opt/extra-pkg".to_string(),
    );
    package.arch = Some("x86_64".to_string());
    package.license = Some("MIT".to_string());
    package.signed_by = Some("cosign:dev".to_string());
    package.extra = PackageExtra {
        notes: Some("contract-test".to_string()),
        provenance: Some("ci".to_string()),
        build_flags: Some("--release".to_string()),
    };

    let id = repo.insert(&package).unwrap();
    let got = repo.get_by_id(id).unwrap().unwrap();

    assert_eq!(got.arch.as_deref(), Some("x86_64"));
    assert_eq!(got.license.as_deref(), Some("MIT"));
    assert_eq!(got.signed_by.as_deref(), Some("cosign:dev"));
    assert_eq!(got.extra.notes.as_deref(), Some("contract-test"));
    assert_eq!(got.extra.provenance.as_deref(), Some("ci"));
    assert_eq!(got.extra.build_flags.as_deref(), Some("--release"));
}

#[test]
fn packages_null_extra_defaults() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();
    let repo = PackageRepository::new(&conn);

    let package = Package::new(
        "plain".to_string(),
        "1.0".to_string(),
        SourceType::Native,
        "main".to_string(),
        "/opt/plain".to_string(),
    );
    let id = repo.insert(&package).unwrap();
    let got = repo.get_by_id(id).unwrap().unwrap();
    assert_eq!(got.extra, PackageExtra::default());
    assert!(got.arch.is_none());
}

#[test]
fn repositories_extra_and_reserved_defaults() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();
    let mgr = RepositoryManager::new(&conn);

    let id = mgr
        .add_repository("extra-repo", "https://example.com/repo", "deb", 50, None)
        .unwrap();

    // Write extra via SQL (DAL insert does not yet expose extra write helper)
    conn.execute(
        "UPDATE repositories SET distro = ?, suite = ?, allow_unsigned = 1, extra = ? WHERE id = ?",
        rusqlite::params![
            "bookworm",
            "main",
            serde_json::to_string(&RepositoryExtra {
                mirror: Some("https://mirror.example".to_string()),
                notes: Some("test".to_string()),
            })
            .unwrap(),
            id
        ],
    )
    .unwrap();

    let got = mgr.get_repository_by_id(id).unwrap().unwrap();
    assert_eq!(got.distro.as_deref(), Some("bookworm"));
    assert_eq!(got.suite.as_deref(), Some("main"));
    assert!(got.allow_unsigned);
    assert_eq!(got.extra.mirror.as_deref(), Some("https://mirror.example"));
    assert_eq!(got.extra.notes.as_deref(), Some("test"));
}

#[test]
fn operations_extra_column_present_and_nullable() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();

    conn.execute(
        "INSERT INTO operations (action, package, source_type, source_name, slot, success, extra)
         VALUES ('install', 'hello', 'native', 'native', 'default', 1, ?)",
        [serde_json::json!({"client": "test-suite", "notes": "op-extra"}).to_string()],
    )
    .unwrap();

    let extra: Option<String> = conn
        .query_row(
            "SELECT extra FROM operations WHERE package = 'hello'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let parsed: ii::core::models::OperationExtra =
        serde_json::from_str(extra.as_deref().unwrap()).unwrap();
    assert_eq!(parsed.client.as_deref(), Some("test-suite"));
    assert_eq!(parsed.notes.as_deref(), Some("op-extra"));
}
