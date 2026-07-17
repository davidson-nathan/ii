//! URL install format types.

use std::path::Path;

/// Install format detected from URL/file
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlFormat {
    /// Tar.gz or .tgz
    TarGz,
    /// Tar.xz
    TarXz,
    /// Tar.bz2
    TarBz2,
    /// Zstd compressed tar
    TarZst,
    /// AppImage
    AppImage,
    /// DEB package
    Deb,
    /// RPM package
    Rpm,
    /// Unknown format
    Unknown,
}

impl UrlFormat {
    /// Detect format from URL or file path
    pub fn from_url(url: &str) -> Self {
        if url.ends_with(".tar.gz") || url.ends_with(".tgz") {
            UrlFormat::TarGz
        } else if url.ends_with(".tar.xz") {
            UrlFormat::TarXz
        } else if url.ends_with(".tar.bz2") || url.ends_with(".tbz2") {
            UrlFormat::TarBz2
        } else if url.ends_with(".tar.zst") || url.ends_with(".tzst") {
            UrlFormat::TarZst
        } else if url.ends_with(".AppImage") {
            UrlFormat::AppImage
        } else if url.ends_with(".deb") {
            UrlFormat::Deb
        } else if url.ends_with(".rpm") {
            UrlFormat::Rpm
        } else {
            UrlFormat::Unknown
        }
    }

    /// Detect format from file path (after download)
    pub fn from_path(path: &Path) -> Self {
        let path_str = path.to_string_lossy();
        let format = Self::from_url(&path_str);

        // If format is Unknown, try to detect from file content (magic bytes)
        if format == UrlFormat::Unknown && path.exists() {
            Self::from_magic_bytes(path)
        } else {
            format
        }
    }

    /// Detect format from file magic bytes
    fn from_magic_bytes(path: &Path) -> Self {
        use std::fs::File;
        use std::io::Read;

        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(_) => return UrlFormat::Unknown,
        };

        let mut buffer = [0u8; 16];
        if file.read_exact(&mut buffer).is_err() {
            return UrlFormat::Unknown;
        }

        // gzip: 0x1f 0x8b
        if buffer[0] == 0x1f && buffer[1] == 0x8b {
            return UrlFormat::TarGz;
        }

        // xz: 0xfd 0x37 0x7a 0x58 0x5a 0x00
        if buffer[0] == 0xfd
            && buffer[1] == 0x37
            && buffer[2] == 0x7a
            && buffer[3] == 0x58
            && buffer[4] == 0x5a
            && buffer[5] == 0x00
        {
            return UrlFormat::TarXz;
        }

        // bzip2: 0x42 0x5a 0x68
        if buffer[0] == 0x42 && buffer[1] == 0x5a && buffer[2] == 0x68 {
            return UrlFormat::TarBz2;
        }

        // zstd: 0x28 0xb5 0x2f 0xfd
        if buffer[0] == 0x28 && buffer[1] == 0xb5 && buffer[2] == 0x2f && buffer[3] == 0xfd {
            return UrlFormat::TarZst;
        }

        // ELF executable (AppImage)
        if buffer[0] == 0x7f
            && buffer[1] == 0x45
            && buffer[2] == 0x4c
            && buffer[3] == 0x46
            && buffer.len() > 9
            && buffer[8] == 0x41
            && buffer[9] == 0x49
        {
            return UrlFormat::AppImage;
        }

        UrlFormat::Unknown
    }

    /// Get file extension for this format
    pub(crate) fn extension(&self) -> &'static str {
        match self {
            UrlFormat::TarGz => "tar.gz",
            UrlFormat::TarXz => "tar.xz",
            UrlFormat::TarBz2 => "tar.bz2",
            UrlFormat::TarZst => "tar.zst",
            UrlFormat::AppImage => "AppImage",
            UrlFormat::Deb => "deb",
            UrlFormat::Rpm => "rpm",
            UrlFormat::Unknown => "bin",
        }
    }
}

