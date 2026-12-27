use super::{LanguageSpec, LanguageTarget};
use crate::core::errors::Result;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Artifact {
    pub version: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub sha512: Option<String>,
    pub archive_name: String,
}

pub type ResolveFuture<'a> = Pin<Box<dyn Future<Output = Result<Artifact>> + Send + 'a>>;

/// Official release resolution is separate from slot ownership and persistence.
pub trait LanguageAdapter: Send + Sync {
    fn identity(&self) -> &'static str;
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a>;
    fn executable(&self) -> &'static str;
}
