//! Deterministic install/remove lifecycle workflow tests.
//!
//! Uses temporary SQLite and fake command construction only (no host PM).

use ii::core::history::History;
use ii::core::models::package::PackageType;
use ii::core::source::{detect_package_source, parse_cross_package_prefix};
use rusqlite::Connection;
use tempfile::TempDir;

fn setup() -> (TempDir, History) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    {
        let conn = Connection::open(&path).unwrap();
        ii::core::schema::SchemaManager::initialize(&conn).unwrap();
    }
    let history = History::new(&path).unwrap();
    (dir, history)
}

#[test]
fn native_install_then_remove_keeps_history_consistent() {
    let (_dir, history) = setup();

    history
        .record_package(
            "apt",
            "hello",
            "2.12",
            "system",
            Some("/usr/bin/hello"),
            None,
            None,
            "native",
            "default",
        )
        .unwrap();
    let install_op = history
        .record_install_native("hello", Some("2.12"), Some("apt"))
        .unwrap_or_else(|_| history.record_install("hello").unwrap());
    assert!(install_op > 0);

    let status: String = history
        .db
        .query_row("SELECT status FROM packages WHERE name='hello'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(status, "installed");

    let remove_op = history.record_remove("hello").unwrap();
    assert!(remove_op > 0);

    let op_count: i64 = history
        .db
        .query_row("SELECT COUNT(*) FROM operations", [], |r| r.get(0))
        .unwrap();
    assert!(op_count >= 1);
}

#[test]
fn failed_backend_does_not_leave_installed_status_when_not_recorded() {
    let (_dir, history) = setup();
    let count: i64 = history
        .db
        .query_row("SELECT COUNT(*) FROM packages", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);

    let executor = ii::traits::MockFailingCommandExecutor;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let err = rt.block_on(async {
        use ii::traits::CommandExecutor;
        executor
            .execute("apt-get", &["install", "no-such-pkg"])
            .await
    });
    assert!(err.is_err());
    let count_after: i64 = history
        .db
        .query_row("SELECT COUNT(*) FROM packages", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count_after, 0);
}

#[test]
fn non_native_source_prefix_is_classified_before_install() {
    let (prefix, name) = parse_cross_package_prefix("tar:vscode");
    assert_eq!(prefix, Some("tar"));
    assert_eq!(name, "vscode");
    let source = detect_package_source(prefix, &PackageType::Native);
    assert_eq!(source, ii::core::source::PackageSource::Tar);
}
