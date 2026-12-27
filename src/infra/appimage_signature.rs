//! Verify type 2 AppImage signatures against an explicitly trusted keyring.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::core::errors::{IiError, Result};

fn invalid() -> IiError {
    IiError::IntegrityError("invalid AppImage ELF signature sections".into())
}

fn number(bytes: &[u8], offset: usize, size: usize, little: bool) -> Result<u64> {
    let slice = bytes.get(offset..offset + size).ok_or_else(invalid)?;
    let mut value = [0u8; 8];
    if little {
        value[..size].copy_from_slice(slice);
        Ok(u64::from_le_bytes(value))
    } else {
        value[8 - size..].copy_from_slice(slice);
        Ok(u64::from_be_bytes(value))
    }
}

fn section_data(
    file: &mut File,
    offset: u64,
    length: u64,
    limit: u64,
    size: u64,
) -> Result<Vec<u8>> {
    if length > limit || offset.checked_add(length).is_none_or(|end| end > size) {
        return Err(invalid());
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut data = vec![0; length as usize];
    file.read_exact(&mut data)?;
    Ok(data)
}

/// The signature covers the raw SHA256 of the file with the
/// .sha256_sig and .sig_key sections replaced by zero bytes. The embedded
/// public key is never used as a trust anchor.
pub fn verify_if_configured(path: &Path) -> Result<Option<String>> {
    let Some(key) = std::env::var_os("II_APPIMAGE_SIGNING_KEY") else {
        return Ok(None);
    };
    verify(path, Path::new(&key))
}

pub fn verify(path: &Path, key: &Path) -> Result<Option<String>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut header = [0u8; 64];
    if file.read(&mut header)? < 16 || &header[..4] != b"\x7fELF" || &header[8..11] != b"AI\x02" {
        return Err(invalid());
    }
    let little = match header[5] {
        1 => true,
        2 => false,
        _ => return Err(invalid()),
    };
    let (table_offset, stride, count, strings, offset_field, size_field, word) = match header[4] {
        1 => (
            number(&header, 32, 4, little)?,
            number(&header, 46, 2, little)?,
            number(&header, 48, 2, little)?,
            number(&header, 50, 2, little)?,
            16,
            20,
            4,
        ),
        2 => (
            number(&header, 40, 8, little)?,
            number(&header, 58, 2, little)?,
            number(&header, 60, 2, little)?,
            number(&header, 62, 2, little)?,
            24,
            32,
            8,
        ),
        _ => return Err(invalid()),
    };
    if stride < (size_field + word) as u64 || count == 0 || strings >= count {
        return Err(invalid());
    }
    let table = section_data(
        &mut file,
        table_offset,
        stride.checked_mul(count).ok_or_else(invalid)?,
        8 * 1024 * 1024,
        size,
    )?;
    let section = |index: u64| -> Result<(u64, u64, u64)> {
        let start = (index * stride) as usize;
        let row = &table[start..start + stride as usize];
        Ok((
            number(row, 0, 4, little)?,
            number(row, offset_field, word, little)?,
            number(row, size_field, word, little)?,
        ))
    };
    let (_, names_offset, names_size) = section(strings)?;
    let names = section_data(&mut file, names_offset, names_size, 4 * 1024 * 1024, size)?;
    let mut signature = None;
    let mut ranges = Vec::new();
    for index in 0..count {
        let (name, offset, length) = section(index)?;
        let name = names.get(name as usize..).ok_or_else(invalid)?;
        let end = name.iter().position(|b| *b == 0).ok_or_else(invalid)?;
        let name = &name[..end];
        if name == b".sha256_sig" || name == b".sig_key" {
            let end = offset.checked_add(length).ok_or_else(invalid)?;
            if offset < 64
                || length == 0
                || length > 1024 * 1024
                || end > size
                || (offset < table_offset + table.len() as u64 && end > table_offset)
                || (offset < names_offset + names_size && end > names_offset)
                || ranges.iter().any(|&(a, b)| offset < b && end > a)
            {
                return Err(invalid());
            }
            ranges.push((offset, end));
            if name == b".sha256_sig" {
                if signature.is_some() {
                    return Err(invalid());
                }
                let data = section_data(&mut file, offset, length, 1024 * 1024, size)?;
                signature = Some(data);
            }
        }
    }
    let signature = signature.ok_or_else(invalid)?;
    let armored = signature.starts_with(b"-----BEGIN PGP SIGNATURE-----");
    if ranges.len() != 2
        || (!armored && (signature.len() < 64 || signature[64..].iter().any(|b| *b != 0)))
    {
        return Err(invalid());
    }
    ranges.sort_unstable();
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    let mut position = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        for &(start, end) in &ranges {
            let from = start.max(position);
            let to = end.min(position + n as u64);
            if from < to {
                buffer[(from - position) as usize..(to - position) as usize].fill(0);
            }
        }
        hash.update(&buffer[..n]);
        position += n as u64;
    }
    if armored {
        let end = signature
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(signature.len());
        if signature[end..].iter().any(|b| *b != 0) {
            return Err(invalid());
        }
        let digest = format!("{:x}", hash.finalize());
        return super::publisher_signatures::verify_openpgp(
            digest.as_bytes(),
            &signature[..end],
            key,
        )
        .map(Some)
        .map_err(IiError::IntegrityError);
    }
    let key_text = std::fs::read_to_string(key)?;
    let key_text = key_text.trim();
    if key_text.len() != 64 || !key_text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(IiError::VerificationFailed(
            "Expected hex Ed25519 public key".into(),
        ));
    }
    let public: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&key_text[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let digest = hash.finalize();
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &public)
        .verify(&digest, &signature[..64])
        .map_err(|_| {
            IiError::VerificationFailed("AppImage signature verification failed".into())
        })?;
    Ok(Some(format!("{:x}", Sha256::digest(&public))))
}
