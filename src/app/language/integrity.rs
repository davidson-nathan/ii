use super::types::LanguageSpec;
use crate::core::errors::{IiError, Result};
use url::Url;

pub fn official_url(value: &str, spec: &LanguageSpec) -> Result<Url> {
    let url = Url::parse(value).map_err(|e| IiError::InvalidOperation(e.to_string()))?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || !url
            .host_str()
            .is_some_and(|host| spec.hosts.contains(&host))
    {
        return Err(IiError::InvalidOperation(format!(
            "unapproved language artifact URL: {value}"
        )));
    }
    Ok(url)
}

pub fn validate_sha256(value: &str) -> Result<()> {
    if value.len() != 64 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(IiError::VerificationFailed("invalid SHA256 digest".into()));
    }
    Ok(())
}
