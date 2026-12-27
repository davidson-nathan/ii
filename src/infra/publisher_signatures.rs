//! Explicit publisher policies for detached signatures. Trust is never taken
//! from the release being verified.
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
#[serde(tag = "format", rename_all = "lowercase", deny_unknown_fields)]
pub enum PublisherSignature {
    Minisign { key: PathBuf },
    Gpg { key: PathBuf },
    Sigstore { identity: String, issuer: String },
}

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct PublisherPolicy {
    /// Exact HTTPS URL prefix ending in a slash, scoped to one publisher.
    pub prefix: String,
    #[serde(flatten)]
    pub signature: PublisherSignature,
}

impl PublisherSignature {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Minisign { .. } => "minisig",
            Self::Gpg { .. } => "asc",
            Self::Sigstore { .. } => "sigstore.json",
        }
    }

    pub fn verify(&self, data: &[u8], signature: &[u8]) -> Result<(), String> {
        if signature.len() > 8 * 1024 * 1024 {
            return Err("Signature exceeds size limit".into());
        }
        match self {
            Self::Minisign { key } => {
                let key = minisign_verify::PublicKey::from_file(key).map_err(|e| e.to_string())?;
                let text = std::str::from_utf8(signature).map_err(|e| e.to_string())?;
                let sig = minisign_verify::Signature::decode(text).map_err(|e| e.to_string())?;
                key.verify(data, &sig, false).map_err(|e| e.to_string())
            }
            Self::Gpg { key } => verify_openpgp(data, signature, key).map(|_| ()),
            Self::Sigstore { identity, issuer } => {
                if identity.trim().is_empty() || issuer.trim().is_empty() {
                    return Err("Sigstore requires an exact identity and issuer".into());
                }
                let policy = sigstore_verifier::VerificationPolicy {
                    cert_identity: sigstore_verifier::IdentityMatch::Exact(identity.clone()),
                    cert_issuer: issuer.clone(),
                };
                sigstore_verifier::SigstoreBlobVerifier::with_static_trust_root()
                    .verify(data, signature, &policy)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
        }
    }
}

pub(crate) fn verify_openpgp(
    data: &[u8],
    signature: &[u8],
    key: &std::path::Path,
) -> Result<String, String> {
    use pgp::parse::stream::{
        DetachedVerifierBuilder, MessageLayer, MessageStructure, VerificationHelper,
    };
    use pgp::parse::Parse;
    use pgp::policy::StandardPolicy;
    use sequoia_openpgp as pgp;

    struct Helper(pgp::Cert);
    impl VerificationHelper for Helper {
        fn get_certs(&mut self, _: &[pgp::KeyHandle]) -> pgp::Result<Vec<pgp::Cert>> {
            Ok(vec![self.0.clone()])
        }
        fn check(&mut self, structure: MessageStructure) -> pgp::Result<()> {
            let mut good = false;
            for layer in structure {
                match layer {
                    MessageLayer::SignatureGroup { results } => {
                        for result in results {
                            result.map_err(|e| anyhow::anyhow!("{e}"))?;
                            good = true;
                        }
                    }
                    _ => return Err(anyhow::anyhow!("Unexpected OpenPGP message layer")),
                }
            }
            if !good {
                return Err(anyhow::anyhow!("No valid OpenPGP signature"));
            }
            Ok(())
        }
    }
    let cert = pgp::Cert::from_file(key).map_err(|e| e.to_string())?;
    if cert.is_tsk() {
        return Err("Expected a public OpenPGP certificate".into());
    }
    let fingerprint = cert.fingerprint().to_hex();
    let policy = StandardPolicy::new();
    let mut verifier = DetachedVerifierBuilder::from_bytes(signature)
        .and_then(|builder| builder.with_policy(&policy, None, Helper(cert)))
        .map_err(|e| e.to_string())?;
    verifier.verify_reader(data).map_err(|e| e.to_string())?;
    super::gpg::check_blocklist(key, fingerprint).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minisign_rejects_modified_data() {
        let key = minisign_verify::PublicKey::from_base64(
            "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3",
        )
        .unwrap();
        let sig = minisign_verify::Signature::decode(
            "untrusted comment: signature from minisign secret key
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=
trusted comment: timestamp:1556193335\tfile:test
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==",
        )
        .unwrap();
        assert!(key.verify(b"test", &sig, false).is_ok());
        assert!(key.verify(b"tampered", &sig, false).is_err());
    }

    #[test]
    fn sigstore_requires_matching_identity_and_data() {
        let verifier = sigstore_verifier::SigstoreBlobVerifier::with_static_trust_root();
        let data = include_bytes!("../../tests/fixtures/sigstore-conformance/a.txt");
        let bundle = include_bytes!(
            "../../tests/fixtures/sigstore-conformance/happy-path-v0.3.sigstore.json"
        );
        let mut policy = sigstore_verifier::VerificationPolicy {
            cert_identity: sigstore_verifier::IdentityMatch::Exact("https://github.com/sigstore-conformance/extremely-dangerous-public-oidc-beacon/.github/workflows/extremely-dangerous-oidc-beacon.yml@refs/heads/main".into()),
            cert_issuer: "https://token.actions.githubusercontent.com".into(),
        };
        assert!(verifier.verify(data, bundle, &policy).is_ok());
        assert!(verifier.verify(b"tampered", bundle, &policy).is_err());
        policy.cert_issuer = "https://example.invalid".into();
        assert!(verifier.verify(data, bundle, &policy).is_err());
    }

    #[test]
    fn openpgp_verifies_only_signed_data() {
        use pgp::policy::StandardPolicy;
        use pgp::serialize::stream::{Message, Signer};
        use pgp::serialize::Serialize;
        use sequoia_openpgp as pgp;
        let (cert, _) = pgp::cert::CertBuilder::new()
            .add_userid("test@example.invalid")
            .add_signing_subkey()
            .generate()
            .unwrap();
        let policy = StandardPolicy::new();
        let key = cert
            .keys()
            .unencrypted_secret()
            .with_policy(&policy, None)
            .supported()
            .alive()
            .revoked(false)
            .for_signing()
            .next()
            .unwrap()
            .key()
            .clone()
            .into_keypair()
            .unwrap();
        let mut signature = Vec::new();
        let message = Message::new(&mut signature);
        let mut signer = Signer::new(message, key)
            .unwrap()
            .detached()
            .build()
            .unwrap();
        std::io::Write::write_all(&mut signer, b"test").unwrap();
        signer.finalize().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("public.pgp");
        let mut bytes = Vec::new();
        cert.serialize(&mut bytes).unwrap();
        std::fs::write(&path, bytes).unwrap();
        assert!(verify_openpgp(b"test", &signature, &path).is_ok());
        assert!(verify_openpgp(b"tampered", &signature, &path).is_err());
    }

    #[test]
    fn policy_parses_explicit_publisher() {
        let policy: PublisherPolicy = serde_json::from_str(
            r#"{"prefix":"https://example.org/releases/","format":"gpg","key":"publisher.asc"}"#,
        )
        .unwrap();
        assert_eq!(policy.signature.extension(), "asc");
    }
}
