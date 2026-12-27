use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ii::core::errors::IiError;
use ii::infra::safe_extract::{extract, ExtractPolicy};

fn tar_entry(
    path: &Path,
    name: &str,
    kind: tar::EntryType,
    mode: u32,
    data: &[u8],
    link: Option<&str>,
) {
    let mut archive = tar::Builder::new(fs::File::create(path).unwrap());
    let mut header = tar::Header::new_gnu();
    // Write the raw name so the test can represent paths rejected by the builder.
    header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
    header.set_entry_type(kind);
    header.set_mode(mode);
    header.set_size(data.len() as u64);
    if let Some(link) = link {
        header.set_link_name(link).unwrap();
    }
    header.set_cksum();
    archive.append(&header, data).unwrap();
    archive.finish().unwrap();
}

fn rejected(name: &str, kind: tar::EntryType, link: Option<&str>) {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("test.tar");
    let dest = temp.path().join("out");
    tar_entry(&archive, name, kind, 0o755, b"", link);
    assert!(matches!(
        extract(&archive, &dest, &ExtractPolicy::default()),
        Err(IiError::IntegrityError(_))
    ));
    assert!(!dest.exists());
}

#[test]
fn rejects_traversal_links_and_special_files() {
    rejected("../escape", tar::EntryType::Regular, None);
    rejected("/etc/passwd", tar::EntryType::Regular, None);
    rejected("evil", tar::EntryType::Symlink, Some("../../../etc/passwd"));
    rejected("evil", tar::EntryType::Symlink, Some("/etc/passwd"));
    rejected("device", tar::EntryType::Char, None);
    rejected("fifo", tar::EntryType::Fifo, None);
    rejected("hard", tar::EntryType::Link, Some("../escape"));
}

#[test]
fn strips_privileged_permissions() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("test.tar");
    let dest = temp.path().join("out");
    tar_entry(
        &archive,
        "bin/tool",
        tar::EntryType::Regular,
        0o6755,
        b"hello",
        None,
    );
    extract(&archive, &dest, &ExtractPolicy::default()).unwrap();
    assert_eq!(fs::read(dest.join("bin/tool")).unwrap(), b"hello");
    assert_eq!(
        fs::metadata(dest.join("bin/tool"))
            .unwrap()
            .permissions()
            .mode()
            & 0o7777,
        0o755
    );
}

#[test]
fn quota_failure_leaves_destination_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("test.tar");
    let dest = temp.path().join("out");
    fs::create_dir(&dest).unwrap();
    tar_entry(
        &archive,
        "large",
        tar::EntryType::Regular,
        0o644,
        &vec![0; 1024 * 1024],
        None,
    );
    let policy = ExtractPolicy {
        max_total_bytes: 512 * 1024,
        ..ExtractPolicy::default()
    };
    assert!(matches!(
        extract(&archive, &dest, &policy),
        Err(IiError::IntegrityError(_))
    ));
    assert_eq!(fs::read_dir(dest).unwrap().count(), 0);
}

#[test]
fn entry_and_depth_limits_apply_to_zip() {
    use std::io::Write;
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("test.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    writer
        .start_file("a/b/c", zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"hello").unwrap();
    writer.finish().unwrap();
    for policy in [
        ExtractPolicy {
            max_entries: 0,
            ..ExtractPolicy::default()
        },
        ExtractPolicy {
            max_path_components: 2,
            ..ExtractPolicy::default()
        },
    ] {
        let dest = temp.path().join("out");
        assert!(matches!(
            extract(&archive, &dest, &policy),
            Err(IiError::IntegrityError(_))
        ));
        assert!(!dest.exists());
    }
}

#[test]
fn rejects_existing_symlink_destination() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("test.tar");
    tar_entry(
        &archive,
        "tool",
        tar::EntryType::Regular,
        0o755,
        b"hello",
        None,
    );
    fs::create_dir(temp.path().join("other")).unwrap();
    std::os::unix::fs::symlink(temp.path().join("other"), temp.path().join("out")).unwrap();
    assert!(extract(
        &archive,
        &temp.path().join("out"),
        &ExtractPolicy::default()
    )
    .is_err());
    assert_eq!(fs::read_dir(temp.path().join("other")).unwrap().count(), 0);
}

fn cpio_entry(out: &mut Vec<u8>, name: &str, mode: u32, inode: u32, links: u32, data: &[u8]) {
    let fields = [
        inode,
        mode,
        0,
        0,
        links,
        0,
        data.len() as u32,
        0,
        0,
        0,
        0,
        name.len() as u32 + 1,
        0,
    ];
    out.extend_from_slice(b"070701");
    for field in fields {
        out.extend_from_slice(format!("{field:08x}").as_bytes());
    }
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

#[test]
fn rpm_payloads_use_the_same_policy() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("payload.cpio");
    let dest = temp.path().join("out");
    let mut payload = Vec::new();
    cpio_entry(&mut payload, "bin/tool", 0o104755, 1, 2, b"");
    cpio_entry(&mut payload, "bin/tool2", 0o104755, 1, 2, b"hello");
    cpio_entry(&mut payload, "TRAILER!!!", 0, 0, 1, b"");
    fs::write(&archive, payload).unwrap();
    extract(&archive, &dest, &ExtractPolicy::default()).unwrap();
    assert_eq!(fs::read(dest.join("bin/tool")).unwrap(), b"hello");
    assert_eq!(
        fs::metadata(dest.join("bin/tool"))
            .unwrap()
            .permissions()
            .mode()
            & 0o7777,
        0o755
    );
}

#[test]
fn rpm_payload_rejects_escaping_links() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("payload.cpio");
    let dest = temp.path().join("out");
    let mut payload = Vec::new();
    cpio_entry(&mut payload, "evil", 0o120777, 1, 1, b"../../etc/passwd");
    cpio_entry(&mut payload, "TRAILER!!!", 0, 0, 1, b"");
    fs::write(&archive, payload).unwrap();
    assert!(matches!(
        extract(&archive, &dest, &ExtractPolicy::default()),
        Err(IiError::IntegrityError(_))
    ));
    assert!(!dest.exists());
}
