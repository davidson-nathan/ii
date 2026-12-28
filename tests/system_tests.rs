//! Run in a disposable Docker container or on the explicitly marked hosted Ubuntu runner.
#[path = "system/common.rs"]
mod common;

use common::{ii, installed, verify_environment};
use rusqlite::{Connection, OpenFlags};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

// Package managers report the installed paths, including /usr/games on Debian.
fn package_executables(target: &str, package: &str) -> Vec<PathBuf> {
    let output = match target {
        "debian" | "ubuntu" => Command::new("dpkg-query").args(["-L", package]).output(),
        "arch" => Command::new("pacman").args(["-Qlq", package]).output(),
        "fedora" => Command::new("rpm").args(["-ql", package]).output(),
        _ => unreachable!(),
    }
    .expect("query package file list");
    assert!(
        output.status.success(),
        "package file query failed: {output:?}"
    );
    String::from_utf8(output.stdout)
        .expect("package paths must be UTF-8")
        .lines()
        .map(Path::new)
        .filter(|path| {
            matches!(
                path.parent().and_then(Path::to_str),
                Some("/usr/bin" | "/usr/sbin" | "/usr/games" | "/bin" | "/sbin")
            ) && path
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
        .map(Path::to_path_buf)
        .collect()
}

fn last_action(package: &str) -> String {
    let db =
        Connection::open_with_flags("/var/lib/ii/ii.db", OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.query_row("SELECT lower(action) FROM operations WHERE package=?1 AND success=1 ORDER BY id DESC LIMIT 1", [package], |row| row.get(0)).unwrap()
}

#[test]
#[ignore = "requires a disposable CI environment"]
fn native_lifecycle() {
    let target = verify_environment();
    let package = "tree";
    assert!(
        !installed(&target, package),
        "tree must be absent before the lifecycle test"
    );
    ii(&["--dry-run", "install", package]);
    assert!(
        !installed(&target, package),
        "dry run changed package state"
    );
    ii(&["install", package]);
    assert!(installed(&target, package));
    let binaries = package_executables(&target, package);
    assert!(!binaries.is_empty(), "no executable installed by {package}");
    assert_eq!(last_action(package), "install");
    ii(&["remove", package]);
    assert!(!installed(&target, package));
    for binary in binaries {
        assert!(
            !binary.exists(),
            "{} remains after removal",
            binary.display()
        );
    }
    assert_eq!(last_action(package), "remove");
}
