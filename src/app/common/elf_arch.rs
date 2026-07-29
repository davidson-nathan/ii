//! ELF binary architecture detection and host validation.
//!
//! Reads the `e_machine` field from an ELF header (offset 18-19) to determine
//! the target architecture of downloaded binaries and AppImages, then compares
//! it against the host architecture.
//!
//! This prevents installing an ARM64 binary on an x86_64 host (which would
//! produce an unhelpful "exec format error" at runtime).

use std::io::Read;
use std::path::Path;

use crate::core::errors::{IiError, Result};

/// ELF machine type: Intel 386.
const EM_386: u16 = 3;
/// ELF machine type: ARM (32-bit).
const EM_ARM: u16 = 40;
/// ELF machine type: AMD x86-64.
const EM_X86_64: u16 = 62;
/// ELF machine type: ARM AARCH64.
const EM_AARCH64: u16 = 183;

/// Map an ELF e_machine value to a human-readable architecture name.
fn elf_machine_name(machine: u16) -> Option<&'static str> {
    match machine {
        EM_X86_64 => Some("x86_64"),
        EM_AARCH64 => Some("aarch64"),
        EM_ARM => Some("arm"),
        EM_386 => Some("i386"),
        _ => None,
    }
}

/// Host architecture name as reported by the kernel at compile time.
///
/// Typical values: `"x86_64"`, `"aarch64"`, `"arm"`, `"i686"`.
fn host_architecture() -> &'static str {
    std::env::consts::ARCH
}

/// Check whether an ELF binary's architecture matches the host machine.
///
/// Reads the first 20 bytes of the file to extract the ELF magic and the
/// `e_machine` field. The check is intentionally lenient:
///
/// - Non-ELF files (no magic) are skipped silently.
/// - ELF files with unknown machine types are skipped silently.
/// - ELF files matching the host architecture pass.
/// - ELF files with a mismatching architecture return an error with a
///   descriptive message naming both the file and host architectures.
///
/// # Errors
///
/// Returns `IiError::ValidationError` when the file architecture does not
/// match the host. Returns `IiError::IoError` when the file cannot be read.
pub fn check_elf_architecture(path: &Path) -> Result<()> {
    let mut file = std::fs::File::open(path).map_err(IiError::IoError)?;
    let mut header = [0u8; 20];
    if file.read_exact(&mut header).is_err() {
        // File too small for a valid ELF header; skip the check.
        return Ok(());
    }

    // Verify the ELF magic number.
    if header[0] != 0x7f || header[1] != b'E' || header[2] != b'L' || header[3] != b'F' {
        return Ok(());
    }

    // Read e_machine (little-endian u16 at offset 18-19).
    let e_machine = u16::from_le_bytes([header[18], header[19]]);

    let file_arch = match elf_machine_name(e_machine) {
        Some(name) => name,
        None => return Ok(()), // Unknown machine type; do not block.
    };

    let host_arch = host_architecture();

    if file_arch != host_arch {
        return Err(IiError::ValidationError(format!(
            "Architecture mismatch: downloaded {} binary but host is {}. \
             Check the download URL for the correct architecture.",
            file_arch, host_arch,
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Build a minimal 20-byte ELF header with the given e_machine value.
    fn elf_header(machine: u16) -> Vec<u8> {
        let mut buf = vec![0u8; 20];
        buf[0] = 0x7f;
        buf[1] = b'E';
        buf[2] = b'L';
        buf[3] = b'F';
        buf[4] = 2; // ELFCLASS64
        buf[5] = 1; // ELFDATA2LSB (little-endian)
        buf[18] = (machine & 0xff) as u8;
        buf[19] = ((machine >> 8) & 0xff) as u8;
        buf
    }

    #[test]
    fn non_elf_file_is_skipped() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("not_elf.bin");
        fs::write(&path, b"hello world").unwrap();
        assert!(check_elf_architecture(&path).is_ok());
    }

    #[test]
    fn elf_with_matching_host_architecture_passes() {
        let host = host_architecture();
        let machine = match host {
            "x86_64" => EM_X86_64,
            "aarch64" => EM_AARCH64,
            "arm" => EM_ARM,
            "i386" | "i686" => EM_386,
            _ => return, // Unknown host arch; cannot construct a "matching" file.
        };

        let temp = TempDir::new().unwrap();
        let path = temp.path().join("matching.elf");
        fs::write(&path, elf_header(machine)).unwrap();
        assert!(
            check_elf_architecture(&path).is_ok(),
            "Expected OK for matching architecture {}",
            host
        );
    }

    #[test]
    fn elf_with_mismatched_architecture_fails() {
        let host = host_architecture();
        // Pick an architecture different from the host.
        let machine = if host == "x86_64" {
            EM_AARCH64
        } else {
            EM_X86_64
        };

        let temp = TempDir::new().unwrap();
        let path = temp.path().join("mismatched.elf");
        fs::write(&path, elf_header(machine)).unwrap();
        let result = check_elf_architecture(&path);
        assert!(
            result.is_err(),
            "Expected error for mismatched architecture"
        );
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Architecture mismatch"));
    }

    #[test]
    fn elf_with_unknown_machine_is_skipped() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("unknown.elf");
        // 0xDEAD is not a known machine type.
        fs::write(&path, elf_header(0xdead)).unwrap();
        assert!(check_elf_architecture(&path).is_ok());
    }
}
