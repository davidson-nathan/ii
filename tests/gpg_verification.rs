use std::process::Command;

use ii::core::errors::IiError;
use ii::infra::gpg::{verify_detached_signature, verify_signature};

#[test]
fn signatures_fail_closed_and_blocklist_is_enforced() {
    if !["gpg", "gpgv"]
        .iter()
        .all(|tool| which::which(tool).is_ok())
    {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("gnupg");
    std::fs::create_dir(&home).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
    let run = |args: &[&str]| {
        Command::new("gpg")
            .arg("--homedir")
            .arg(&home)
            .args([
                "--batch",
                "--yes",
                "--pinentry-mode",
                "loopback",
                "--passphrase",
                "",
            ])
            .args(args)
            .output()
            .unwrap()
    };
    let generated = run(&[
        "--quick-generate-key",
        "ii test <test@example.invalid>",
        "ed25519",
        "sign",
        "1d",
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let exported = run(&["--export"]);
    assert!(exported.status.success());
    let key = temp.path().join("trusted.gpg");
    std::fs::write(&key, exported.stdout).unwrap();
    let data = temp.path().join("data");
    let sig = temp.path().join("data.sig");
    let inline = temp.path().join("InRelease");
    std::fs::write(&data, b"original").unwrap();
    let signed = run(&[
        "--output",
        sig.to_str().unwrap(),
        "--detach-sign",
        data.to_str().unwrap(),
    ]);
    assert!(signed.status.success());
    let signed = run(&[
        "--output",
        inline.to_str().unwrap(),
        "--clearsign",
        data.to_str().unwrap(),
    ]);
    assert!(signed.status.success());
    let fingerprint =
        ii::infra::gpg::verify_detached_signature_with_fingerprint(&data, &sig, &key).unwrap();
    verify_signature(&inline, &key).unwrap();
    // Build a minimal type 2 ELF with the signature sections used by AppImage.
    let image = temp.path().join("test.AppImage");
    let mut elf = vec![0u8; 4864];
    elf[..4].copy_from_slice(b"\x7fELF");
    elf[4] = 2;
    elf[5] = 1;
    elf[8..11].copy_from_slice(b"AI\x02");
    elf[40..48].copy_from_slice(&4608u64.to_le_bytes());
    elf[58..60].copy_from_slice(&64u16.to_le_bytes());
    elf[60..62].copy_from_slice(&4u16.to_le_bytes());
    elf[62..64].copy_from_slice(&1u16.to_le_bytes());
    let names = b"\0.shstrtab\0.sha256_sig\0.sig_key\0";
    elf[4480..4480 + names.len()].copy_from_slice(names);
    for (index, name, offset, length) in [
        (1usize, 1u32, 4480u64, names.len() as u64),
        (2, 11, 256, 4096),
        (3, 23, 4352, 64),
    ] {
        let start = 4608 + index * 64;
        elf[start..start + 4].copy_from_slice(&name.to_le_bytes());
        elf[start + 24..start + 32].copy_from_slice(&offset.to_le_bytes());
        elf[start + 32..start + 40].copy_from_slice(&length.to_le_bytes());
    }
    use sha2::{Digest, Sha256};
    let digest = temp.path().join("digest");
    let signature = temp.path().join("image.asc");
    std::fs::write(&digest, format!("{:x}", Sha256::digest(&elf))).unwrap();
    let signed = run(&[
        "--armor",
        "--output",
        signature.to_str().unwrap(),
        "--detach-sign",
        digest.to_str().unwrap(),
    ]);
    assert!(signed.status.success());
    let image_signature = std::fs::read(signature).unwrap();
    elf[256..256 + image_signature.len()].copy_from_slice(&image_signature);
    std::fs::write(&image, &elf).unwrap();
    assert_eq!(
        ii::infra::appimage_signature::verify(&image, &key)
            .unwrap()
            .as_deref(),
        Some(fingerprint.as_str())
    );
    elf[70] ^= 1;
    std::fs::write(&image, &elf).unwrap();
    assert!(matches!(
        ii::infra::appimage_signature::verify(&image, &key),
        Err(IiError::IntegrityError(_))
    ));
    std::fs::write(&data, b"tampered").unwrap();
    assert!(matches!(
        verify_detached_signature(&data, &sig, &key),
        Err(IiError::IntegrityError(_))
    ));
    std::fs::write(&inline, b"unsigned").unwrap();
    assert!(matches!(
        verify_signature(&inline, &key),
        Err(IiError::IntegrityError(_))
    ));
    std::fs::write(&data, b"original").unwrap();
    std::fs::write(temp.path().join("blocked-fingerprints"), fingerprint).unwrap();
    assert!(matches!(
        verify_detached_signature(&data, &sig, &key),
        Err(IiError::IntegrityError(_))
    ));
}
