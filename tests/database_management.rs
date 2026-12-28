use ii::core::db::{self, migrations};
use rusqlite::Connection;
use std::process::Command;

#[test]
fn unsupported_schemas_are_not_upgraded_or_modified() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ii.db");
    let conn = db::open(&path).unwrap();
    conn.execute_batch("PRAGMA user_version=1;").unwrap();
    drop(conn);
    assert!(db::open(&path).is_err());
    assert_eq!(migrations::inspect(&path).unwrap(), 1);
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA user_version=99").unwrap();
    drop(conn);
    assert!(db::open(&path).is_err());
    assert_eq!(migrations::inspect(&path).unwrap(), 99);
    assert!(!dir.path().read_dir().unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with("ii-migration-")));
}

#[test]
fn selection_and_downgrade_preview_are_isolated() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let conn = db::open(&path).unwrap();
    drop(conn);
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ii"))
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .args(["--user"])
            .args(args)
            .output()
            .unwrap()
    };
    assert!(run(&["db", "add", "a", path.to_str().unwrap()])
        .status
        .success());
    assert!(run(&["db", "use", "a"]).status.success());
    let preview = run(&["db", "downgrade", "--to", "1", "--dry-run"]);
    assert!(!preview.status.success());
    assert!(String::from_utf8_lossy(&preview.stderr).contains("minimum supported schema"));
    assert!(!run(&["db", "downgrade", "--to", "1"]).status.success());
    assert_eq!(migrations::inspect(&path).unwrap(), 2);
    let backup = dir.path().join("backup.db");
    assert!(run(&["db", "backup", backup.to_str().unwrap()])
        .status
        .success());
    assert_eq!(
        Connection::open(backup)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        2
    );
}

#[test]
fn list_and_restore_preserve_existing_databases() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("snapshot.db");
    drop(db::open(&source).unwrap());
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ii"))
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .env_remove("II_DATABASE_PATH")
            .args(["--user"])
            .args(args)
            .output()
            .unwrap()
    };
    let source = source.to_str().unwrap();
    assert!(run(&["db", "add", "work", source]).status.success());
    assert!(run(&["db", "use", "work"]).status.success());
    let list = run(&["db", "list", "--json"]);
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let list: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list["active"], "work");
    assert_eq!(list["default"], "work");
    assert_eq!(list["databases"].as_array().unwrap().len(), 2);
    let list = run(&["--database", "standard", "db", "list", "--json"]);
    assert!(list.status.success());
    let list: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list["active"], "standard");
    assert_eq!(list["default"], "work");

    let first = dir.path().join("snapshot.restored.db");
    let second = dir.path().join("snapshot.restored-1.db");
    assert!(run(&["db", "restore", source, "--dry-run"])
        .status
        .success());
    assert!(!first.exists());
    assert!(run(&["db", "restore", source]).status.success());
    assert!(first.is_file());
    assert!(run(&["db", "restore", source]).status.success());
    assert!(second.is_file());
    assert!(
        !run(&["db", "restore", source, "--to", first.to_str().unwrap()])
            .status
            .success()
    );
    assert_eq!(migrations::inspect(&first).unwrap(), 2);
    assert_eq!(migrations::inspect(&second).unwrap(), 2);

    #[cfg(unix)]
    {
        let link = dir.path().join("dangling.db");
        std::os::unix::fs::symlink(dir.path().join("missing.db"), &link).unwrap();
        assert!(
            !run(&["db", "restore", source, "--to", link.to_str().unwrap()])
                .status
                .success()
        );
        assert!(std::fs::symlink_metadata(link)
            .unwrap()
            .file_type()
            .is_symlink());
    }
}

#[test]
fn all_upgrades_include_standard_and_deduplicate_files() {
    let dir = tempfile::tempdir().unwrap();
    let standard = dir.path().join("standard.db");
    let other = dir.path().join("other.db");
    drop(db::open(&standard).unwrap());
    drop(db::open(&other).unwrap());
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ii"))
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .env("II_DATABASE_PATH", &standard)
            .args(["--user"])
            .args(args)
            .output()
            .unwrap()
    };
    for (name, path) in [("same", &standard), ("other", &other)] {
        let output = run(&["db", "add", name, path.to_str().unwrap()]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let output = run(&["db", "upgrade", "--all", "--dry-run"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("standard: schema"));
    assert!(text.contains("other: schema"));
    assert!(!text.contains("same: schema"));

    Connection::open(&other)
        .unwrap()
        .execute_batch("PRAGMA user_version=99")
        .unwrap();
    let output = run(&["db", "upgrade", "--all", "--dry-run"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("schema 99"));
    let output = run(&["--database", "other", "db", "upgrade", "--dry-run"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("schema 99"));
}
