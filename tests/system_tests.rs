//! Run exclusively through scripts/docker-test.sh.
#[path = "system/common.rs"]
mod common;

use common::{ii, installed, verify_container};
use rusqlite::{Connection, OpenFlags};

fn last_action() -> String {
    let db =
        Connection::open_with_flags("/var/lib/ii/ii.db", OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.query_row("SELECT lower(action) FROM operations WHERE package='htop' AND success=1 ORDER BY id DESC LIMIT 1", [], |row| row.get(0)).unwrap()
}

#[test]
#[ignore = "requires a disposable ii Docker image"]
fn native_lifecycle() {
    let target = verify_container();
    assert!(!installed(&target), "htop must be absent in the image");
    ii(&["--dry-run", "install", "htop"]);
    assert!(!installed(&target), "dry run changed package state");
    ii(&["install", "htop"]);
    assert!(installed(&target));
    assert!(std::path::Path::new("/usr/bin/htop").is_file());
    assert_eq!(last_action(), "install");
    ii(&["remove", "htop"]);
    assert!(!installed(&target));
    assert!(!std::path::Path::new("/usr/bin/htop").exists());
    assert_eq!(last_action(), "remove");
}
