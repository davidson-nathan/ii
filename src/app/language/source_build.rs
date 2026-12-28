//! Verified upstream source builds, installed through a staged DESTDIR.
use super::adapter::{Artifact, LanguageAdapter, ResolveFuture};
use super::{archives::get, integrity, LanguageSpec, LanguageTarget, OfficialProvider};
use crate::core::errors::{IiError, Result};
use serde::Deserialize;

pub struct SourceRelease {
    pub provider: OfficialProvider,
}

#[derive(Deserialize)]
struct PerlRelease {
    #[serde(rename = "version")]
    _version: String,
    download_url: String,
    checksum_sha256: String,
    maturity: String,
}
#[derive(Deserialize)]
struct PhpRelease {
    version: String,
    source: Vec<PhpSource>,
}
#[derive(Deserialize)]
struct PhpSource {
    filename: String,
    sha256: String,
}
#[derive(Deserialize)]
struct PythonRelease {
    name: String,
    pre_release: bool,
    is_published: bool,
}

fn artifact(
    version: String,
    url: String,
    sha256: String,
    name: String,
    spec: &LanguageSpec,
) -> Result<Artifact> {
    super::target::validate_version(&version).map_err(IiError::InvalidOperation)?;
    integrity::official_url(&url, spec)?;
    integrity::validate_sha256(&sha256)?;
    Ok(Artifact {
        version,
        url,
        sha256,
        sha512: None,
        archive_name: name,
    })
}

impl LanguageAdapter for SourceRelease {
    fn identity(&self) -> &'static str {
        super::catalog::provider_name(self.provider)
    }
    fn executable(&self) -> &'static str {
        match self.provider {
            OfficialProvider::Cpython => "python3",
            OfficialProvider::Php => "php",
            OfficialProvider::Perl => "perl",
            OfficialProvider::Ruby => "ruby",
            _ => "invalid",
        }
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let requested = target.version.as_deref();
            if requested.is_some_and(|v| !v.bytes().all(|b| b.is_ascii_digit() || b == b'.')) {
                return Err(IiError::InvalidOperation(
                    "source versions must be numeric".into(),
                ));
            }
            match self.provider {
                OfficialProvider::Perl => {
                    let endpoint = match requested {
                        Some(v) if v.matches('.').count() >= 2 => {
                            format!("https://api.metacpan.org/v1/release/perl-{v}")
                        }
                        _ => "https://api.metacpan.org/v1/release/perl".into(),
                    };
                    let r: PerlRelease = serde_json::from_str(&get(&endpoint, spec).await?)?;
                    let version = r
                        .download_url
                        .rsplit('/')
                        .next()
                        .and_then(|s| s.strip_prefix("perl-"))
                        .and_then(|s| s.strip_suffix(".tar.gz"))
                        .ok_or_else(|| {
                            IiError::VerificationFailed("invalid Perl archive name".into())
                        })?
                        .to_string();
                    if r.maturity != "released"
                        || !super::archives::matches_version(&version, requested)
                    {
                        return Err(IiError::LanguageOperationFailed(
                            "no matching Perl release".into(),
                        ));
                    }
                    let name = r.download_url.rsplit('/').next().unwrap_or_default().into();
                    artifact(version, r.download_url, r.checksum_sha256, name, spec)
                }
                OfficialProvider::Php => {
                    let endpoint = match requested {
                        Some(v) => {
                            format!("https://www.php.net/releases/index.php?json&version={v}")
                        }
                        None => "https://www.php.net/releases/index.php?json&version=8".into(),
                    };
                    let r: PhpRelease = serde_json::from_str(&get(&endpoint, spec).await?)?;
                    if !super::archives::matches_version(&r.version, requested) {
                        return Err(IiError::LanguageOperationFailed(
                            "no matching PHP release".into(),
                        ));
                    }
                    let file = r
                        .source
                        .into_iter()
                        .find(|f| f.filename.ends_with(".tar.xz"))
                        .ok_or_else(|| {
                            IiError::VerificationFailed("missing PHP source checksum".into())
                        })?;
                    let url = format!("https://www.php.net/distributions/{}", file.filename);
                    artifact(r.version, url, file.sha256, file.filename, spec)
                }
                OfficialProvider::Cpython => {
                    // python.org publishes signatures. The official pyenv build definitions
                    // also publish SHA256 for the same upstream CPython source archives.
                    let raw = get(
                        "https://www.python.org/api/v2/downloads/release/?is_published=true",
                        spec,
                    )
                    .await?;
                    let releases: Vec<PythonRelease> = serde_json::from_str(&raw)?;
                    let mut versions = releases
                        .iter()
                        .filter(|r| r.is_published && !r.pre_release)
                        .filter_map(|r| r.name.strip_prefix("Python 3."))
                        .map(|v| format!("3.{v}"))
                        .filter(|v| super::archives::matches_version(v, requested))
                        .filter_map(|v| {
                            v.split('.')
                                .map(str::parse::<u32>)
                                .collect::<std::result::Result<Vec<_>, _>>()
                                .ok()
                                .map(|n| (n, v))
                        })
                        .collect::<Vec<_>>();
                    versions.sort_by(|a, b| b.0.cmp(&a.0));
                    let version = versions.into_iter().next().map(|(_, v)| v).ok_or_else(|| {
                        IiError::LanguageOperationFailed("no matching CPython release".into())
                    })?;
                    let release: serde_json::Value = serde_json::from_str(
                        &get(
                            "https://api.github.com/repos/pyenv/pyenv/commits/master",
                            spec,
                        )
                        .await?,
                    )?;
                    let commit = release["sha"]
                        .as_str()
                        .filter(|s| s.len() == 40 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                        .ok_or_else(|| {
                            IiError::VerificationFailed("invalid pyenv revision".into())
                        })?;
                    let recipe = get(&format!("https://raw.githubusercontent.com/pyenv/pyenv/{commit}/plugins/python-build/share/python-build/{version}"), spec).await?;
                    let name = format!("Python-{version}.tar.xz");
                    let url = format!("https://www.python.org/ftp/python/{version}/{name}");
                    let hash = recipe
                        .split_whitespace()
                        .find_map(|s| {
                            s.trim_matches(['"', '\'', '\\'])
                                .strip_prefix(&format!("{url}#"))
                        })
                        .ok_or_else(|| {
                            IiError::VerificationFailed("no SHA256 in pyenv CPython recipe".into())
                        })?;
                    artifact(version, url, hash.into(), name, spec)
                }
                OfficialProvider::Ruby => {
                    let page =
                        get("https://www.ruby-lang.org/en/downloads/releases/", spec).await?;
                    let mut selected = None;
                    for row in page.split("<tr>").skip(1) {
                        let Some(part) = row
                            .split("href=\"https://cache.ruby-lang.org/pub/ruby/")
                            .nth(1)
                        else {
                            continue;
                        };
                        let Some(path) = part.split('"').next() else {
                            continue;
                        };
                        let Some(version) = path
                            .rsplit('/')
                            .next()
                            .and_then(|s| s.strip_prefix("ruby-"))
                            .and_then(|s| s.strip_suffix(".tar.gz"))
                        else {
                            continue;
                        };
                        if !super::archives::matches_version(version, requested) {
                            continue;
                        }
                        let Some(news) = row
                            .split("href=\"/en/news/")
                            .nth(1)
                            .and_then(|s| s.split('"').next())
                        else {
                            continue;
                        };
                        selected = Some((
                            version.to_string(),
                            format!("https://cache.ruby-lang.org/pub/ruby/{path}"),
                            format!("https://www.ruby-lang.org/en/news/{news}"),
                        ));
                        break;
                    }
                    let (version, url, news) = selected.ok_or_else(|| {
                        IiError::LanguageOperationFailed("no matching Ruby release".into())
                    })?;
                    let page = get(&news, spec).await?;
                    let start = page.find(&url).ok_or_else(|| {
                        IiError::VerificationFailed("Ruby announcement lacks archive".into())
                    })?;
                    let hash = page[start..]
                        .split("SHA256:")
                        .nth(1)
                        .and_then(|s| s.split_whitespace().next())
                        .ok_or_else(|| {
                            IiError::VerificationFailed("Ruby announcement lacks SHA256".into())
                        })?;
                    let name = format!("ruby-{version}.tar.gz");
                    artifact(version, url, hash.into(), name, spec)
                }
                _ => Err(IiError::UnsupportedOperation(
                    "unsupported source build".into(),
                )),
            }
        })
    }
}

/// Run the verified upstream build system with an isolated installation destination.
pub async fn build(
    provider: OfficialProvider,
    source: &std::path::Path,
    destination: &std::path::Path,
    scratch: &std::path::Path,
    staged: &std::path::Path,
) -> Result<()> {
    use crate::traits::{CommandExecutor, RealCommandExecutor};
    let prefix = destination
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(destination.into()))?;
    let source = source
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(source.into()))?;
    let destdir = scratch.join("destdir");
    let destdir_str = destdir
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(destdir.clone()))?;
    let prefix_arg = format!("--prefix={prefix}");
    let executor = RealCommandExecutor;
    let run = |program: &str, args: &[&str]| {
        let mut command = vec!["-C", source, program];
        command.extend_from_slice(args);
        // Keep argument vectors owned across the asynchronous call.
        command.into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    let configure = if provider == OfficialProvider::Perl {
        run("./Configure", &["-des", &format!("-Dprefix={prefix}")])
    } else {
        let mut args = vec![prefix_arg.as_str()];
        match provider {
            OfficialProvider::Cpython => args.push("--without-ensurepip"),
            OfficialProvider::Ruby => args.push("--disable-install-doc"),
            OfficialProvider::Php => {
                args.push("--disable-cgi");
                args.push("--with-openssl");
                args.push("--with-zlib");
            }
            _ => {
                return Err(IiError::UnsupportedOperation(
                    "unsupported source build".into(),
                ))
            }
        }
        run("./configure", &args)
    };
    let refs = configure.iter().map(String::as_str).collect::<Vec<_>>();
    executor.execute("env", &refs).await?;
    let make = run("make", &["-j4"]);
    executor
        .execute("env", &make.iter().map(String::as_str).collect::<Vec<_>>())
        .await?;
    let install = run("make", &["install", &format!("DESTDIR={destdir_str}")]);
    executor
        .execute(
            "env",
            &install.iter().map(String::as_str).collect::<Vec<_>>(),
        )
        .await?;
    let installed = destdir.join(
        destination
            .strip_prefix("/")
            .map_err(|e| IiError::InvalidOperation(e.to_string()))?,
    );
    std::fs::rename(installed, staged)?;
    Ok(())
}
