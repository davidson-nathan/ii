//! Persistent publisher trust, scoped to a repository or HTTPS path.
use super::publisher_signatures::{PublisherPolicy, PublisherSignature};
use crate::{Config, IiError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, clap::Subcommand)]
pub enum Action {
    /// Show cached Sigstore trust status
    Status,
    /// Refresh Sigstore trust using authenticated TUF metadata
    Refresh,
    List,
    Show {
        source: String,
    },
    Add {
        source: String,
        #[arg(long)]
        key: Option<PathBuf>,
        #[arg(long)]
        identity: Option<String>,
        #[arg(long)]
        issuer: Option<String>,
    },
    /// Block a trusted key while keeping the signature requirement
    Revoke {
        source: String,
        fingerprint: String,
    },
    Remove {
        source: String,
        #[arg(long)]
        fingerprint: Option<String>,
    },
    Mode {
        #[arg(value_enum)]
        mode: Mode,
    },
}
#[derive(Debug, Default, Clone, Copy, PartialEq, clap::ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Adaptive,
    Strict,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Store {
    mode: Mode,
    publishers: Vec<Entry>,
}
#[derive(Serialize, Deserialize)]
struct Entry {
    prefix: String,
    fingerprint: String,
    #[serde(default)]
    revoked: bool,
    signature: PublisherSignature,
}
fn invalid(e: impl ToString) -> IiError {
    IiError::VerificationFailed(e.to_string())
}
fn read(root: &Path) -> Result<Store> {
    match fs::read_to_string(root.join("trust.toml")) {
        Ok(s) => toml::from_str(&s).map_err(invalid),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
        Err(e) => Err(e.into()),
    }
}
fn normalize(source: &str) -> Result<String> {
    let s = if source.contains("://") {
        source.to_owned()
    } else {
        format!("https://{source}")
    };
    let mut u = url::Url::parse(&s).map_err(invalid)?;
    if u.scheme() != "https"
        || u.query().is_some()
        || u.fragment().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return Err(invalid("Expected an HTTPS publisher path"));
    }
    let path = format!("{}/", u.path().trim_end_matches('/'));
    u.set_path(&path);
    if u.host_str() == Some("github.com") {
        return Ok(u.to_string().to_ascii_lowercase());
    }
    Ok(u.to_string())
}
pub fn fingerprint(sig: &PublisherSignature) -> Result<String> {
    Ok(match sig {
        PublisherSignature::Minisign { key } | PublisherSignature::Gpg { key } => {
            format!("{:x}", Sha256::digest(fs::read(key)?))
        }
        PublisherSignature::Sigstore { identity, issuer } => format!("{identity} ({issuer})"),
    })
}
pub fn resolve(config: &Config, urls: &[&str]) -> Result<(bool, Vec<PublisherSignature>)> {
    let system = Path::new("/etc/ii");
    let canonical: Vec<String> = urls
        .iter()
        .map(|s| {
            if let Ok(u) = url::Url::parse(s) {
                let path = format!("{}{}", u.origin().ascii_serialization(), u.path());
                if u.host_str() == Some("github.com") {
                    return path.to_ascii_lowercase();
                }
                path
            } else {
                s.to_string()
            }
        })
        .collect();
    let urls = &canonical;
    let mut strict = false;
    let mut keys = vec![];
    let mut matched = None;
    for root in [system, config.root_dir.as_path()] {
        let mut add = |prefix: &str, sig: PublisherSignature, pin: Option<String>| -> Result<()> {
            let prefix = normalize(prefix)?;
            if urls.iter().any(|url| url.starts_with(&prefix)) {
                if matched.as_ref().is_some_and(|p| p != &prefix) {
                    return Err(invalid("Overlapping publisher policies"));
                }
                if let Some(pin) = pin {
                    if fingerprint(&sig)? != pin {
                        return Err(invalid("Trusted publisher key changed"));
                    }
                }
                matched = Some(prefix);
                keys.push(sig);
            }
            Ok(())
        };
        let store = read(root)?;
        strict |= store.mode == Mode::Strict;
        let mut revoked = false;
        for entry in store.publishers {
            if entry.revoked {
                revoked |= urls.iter().any(|u| u.starts_with(&entry.prefix));
                continue;
            }
            add(&entry.prefix, entry.signature, Some(entry.fingerprint))?;
        }
        if revoked && keys.is_empty() {
            return Err(invalid(
                "Publisher key revoked. Configure a replacement key",
            ));
        }
        if root == config.root_dir || matched.is_some() {
            break;
        }
    }
    if keys.is_empty() {
        if let Some(path) = std::env::var_os("II_SIGNATURE_POLICIES") {
            let policies: Vec<PublisherPolicy> = serde_json::from_slice(&fs::read(path)?)?;
            let mut selected = None;
            for policy in policies {
                let prefix = normalize(&policy.prefix)?;
                if urls.iter().any(|u| u.starts_with(&prefix)) {
                    if selected.is_some() {
                        return Err(invalid("Multiple publisher policies match URL"));
                    }
                    selected = Some(policy.signature);
                }
            }
            keys.extend(selected);
        }
    }
    Ok((strict, keys))
}
pub fn run(config: &Config, action: Action, yes: bool, non_interactive: bool) -> Result<()> {
    match action {
        Action::Status => return super::sigstore_trust::status().map_err(invalid),
        Action::Refresh => {
            if config.dry_run() {
                return Ok(());
            }
            return super::sigstore_trust::refresh().map_err(invalid);
        }
        _ => {}
    }
    let root = &config.root_dir;
    let mut store = read(root)?;
    let mut copy = None;
    match action {
        Action::Status | Action::Refresh => unreachable!("handled before publisher trust"),
        Action::List | Action::Show { .. } => {
            let filter = if let Action::Show { source } = action {
                Some(normalize(&source)?)
            } else {
                None
            };
            println!("Mode: {:?}", store.mode);
            for e in store.publishers {
                if filter.as_ref().is_none_or(|f| f == &e.prefix) {
                    println!(
                        "{}  {}  {}",
                        e.prefix,
                        e.fingerprint,
                        if e.revoked { "revoked" } else { "trusted" }
                    );
                }
            }
            return Ok(());
        }
        Action::Mode { mode } => store.mode = mode,
        Action::Revoke {
            source,
            fingerprint,
        } => {
            let prefix = normalize(&source)?;
            let entry = store
                .publishers
                .iter_mut()
                .find(|e| e.prefix == prefix && e.fingerprint == fingerprint)
                .ok_or_else(|| invalid("Unknown key"))?;
            entry.revoked = true;
            println!("Revoke {fingerprint} for {prefix}");
        }
        Action::Remove {
            source,
            fingerprint,
        } => {
            let prefix = normalize(&source)?;
            let n = store.publishers.len();
            store.publishers.retain(|e| {
                e.prefix != prefix || fingerprint.as_ref().is_some_and(|f| f != &e.fingerprint)
            });
            if n == store.publishers.len() {
                return Err(invalid("No matching trust entry"));
            }
            println!("Remove trust for {prefix}");
        }
        Action::Add {
            source,
            key,
            identity,
            issuer,
        } => {
            let prefix = normalize(&source)?;
            let mut sig = match (key, identity, issuer) {
                (Some(key), None, None) => {
                    use sequoia_openpgp::parse::Parse;
                    if minisign_verify::PublicKey::from_file(&key).is_ok() {
                        PublisherSignature::Minisign { key }
                    } else {
                        let cert = sequoia_openpgp::Cert::from_file(&key).map_err(invalid)?;
                        if cert.is_tsk() {
                            return Err(invalid("Use a public certificate"));
                        }
                        println!("OpenPGP fingerprint: {}", cert.fingerprint());
                        PublisherSignature::Gpg { key }
                    }
                }
                (None, Some(identity), Some(issuer))
                    if !identity.trim().is_empty() && !issuer.trim().is_empty() =>
                {
                    PublisherSignature::Sigstore { identity, issuer }
                }
                _ => return Err(invalid("Supply --key or both --identity and --issuer")),
            };
            let pin = fingerprint(&sig)?;
            if let PublisherSignature::Minisign { key } | PublisherSignature::Gpg { key } = &mut sig
            {
                let dest = root.join("publisher-keys").join(&pin);
                copy = Some((key.clone(), dest.clone(), pin.clone()));
                *key = dest;
            }
            if store
                .publishers
                .iter()
                .any(|e| e.prefix == prefix && e.fingerprint == pin)
            {
                return Err(invalid("Publisher already trusted"));
            }
            println!("Verify independently before trusting {prefix}\nKey file SHA-256 or identity: {pin}");
            store.publishers.push(Entry {
                revoked: false,
                prefix,
                fingerprint: pin,
                signature: sig,
            });
        }
    }
    if config.dry_run() {
        return Ok(());
    }
    if !yes
        && (non_interactive || !crate::cli::prompts::confirm("Apply this publisher trust change?")?)
    {
        return Err(invalid("Trust change cancelled"));
    }
    fs::create_dir_all(root)?;
    if let Some((src, dest, pin)) = copy {
        let bytes = fs::read(src)?;
        if format!("{:x}", Sha256::digest(&bytes)) != pin {
            return Err(invalid("Key changed during confirmation"));
        }
        fs::create_dir_all(root.join("publisher-keys"))?;
        if !dest.try_exists()? {
            let mut f = fs::File::create_new(dest)?;
            std::io::Write::write_all(&mut f, &bytes)?;
        }
    }
    let temp = tempfile::NamedTempFile::new_in(root)?;
    fs::write(
        temp.path(),
        toml::to_string_pretty(&store).map_err(invalid)?,
    )?;
    temp.persist(root.join("trust.toml")).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn publisher_trust_survives_reload_and_revocation_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            root_dir: dir.path().to_owned(),
            ..Default::default()
        };
        let source = "github.com/Owner/Tool".to_owned();
        run(
            &config,
            Action::Add {
                source: source.clone(),
                key: None,
                identity: Some("publisher".into()),
                issuer: Some("issuer".into()),
            },
            true,
            true,
        )
        .unwrap();
        let url = "https://github.com/owner/tool/releases/download/v1/tool";
        assert_eq!(resolve(&config, &[url]).unwrap().1.len(), 1);
        assert!(
            resolve(&config, &["https://github.com/owner/tool-other/file"])
                .unwrap()
                .1
                .is_empty()
        );
        run(
            &config,
            Action::Revoke {
                source: source.clone(),
                fingerprint: "publisher (issuer)".into(),
            },
            true,
            true,
        )
        .unwrap();
        assert!(resolve(&config, &[url]).is_err());
        run(
            &config,
            Action::Remove {
                source,
                fingerprint: None,
            },
            true,
            true,
        )
        .unwrap();
        run(&config, Action::Mode { mode: Mode::Strict }, true, true).unwrap();
        assert!(resolve(&config, &[url]).unwrap().0);
    }
}
