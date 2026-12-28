pub mod ansi;
pub mod appimage_signature;
pub mod archive;
pub mod command;
pub mod cursor;
pub mod debug;
pub mod download;
pub mod encoding;
pub mod file_match;
pub mod gpg;
pub mod html_links;
pub mod loading_animations;
pub mod path;
pub mod progress;
pub mod random;
pub mod rate_limit;
pub mod safe_extract;
pub mod sandbox;
pub mod sync;
pub mod temp;
pub mod terminal;
pub mod unix;
pub mod verification;
pub mod version_text;

pub mod publisher_signatures;
#[cfg(feature = "sigstore")]
pub mod sigstore_trust;
pub mod trust;
#[cfg(not(feature = "sigstore"))]
pub mod sigstore_trust {
    pub fn status() -> Result<(), String> {
        Err("Sigstore support requires the sigstore feature".into())
    }
    pub fn refresh() -> Result<(), String> {
        status()
    }
}
