//! Explicit publisher policies for detached signatures. Trust is never taken
//! from the release being verified.
use serde::Deserialize;
use std::path::PathBuf;

#[cfg(feature = "sigstore")]
fn verify_sigstore(
    data: &[u8],
    signature: &[u8],
    identity: &str,
    issuer: &str,
) -> Result<(), String> {
    use sigstore_types::{
        bundle::X509Certificate, Bundle, KindVersion, MediaType, VerificationMaterialContent,
    };
    use sigstore_verify::{VerificationPolicy, Verifier};

    if identity.trim().is_empty() || issuer.trim().is_empty() {
        return Err("Sigstore requires an exact identity and issuer".into());
    }
    let json = std::str::from_utf8(signature).map_err(|e| e.to_string())?;
    let mut bundle = Bundle::from_json(json).map_err(|e| e.to_string())?;
    sigstore_verify::bundle::validate_bundle(&bundle).map_err(|e| e.to_string())?;
    let entries = &bundle.verification_material.tlog_entries;
    // The previous verifier required a Rekor SET and an inclusion proof for
    // every entry. Do not accept a TSA timestamp or a v2 entry in their place.
    if entries.is_empty()
        || entries.iter().any(|entry| {
            !matches!(
                entry.kind_version,
                KindVersion::HashedRekordV001 | KindVersion::DsseV001 | KindVersion::IntotoV002
            ) || entry.integrated_time.is_none()
                || entry.inclusion_promise.is_none()
                || entry.inclusion_proof.is_none()
        })
    {
        return Err("Sigstore requires Rekor v1 timestamps and inclusion proofs".into());
    }
    let mut root = super::sigstore_trust::root()?;
    // Keep only the final CA in each authenticated chain as a trust anchor.
    // Intermediate certificates must be validated along the signing path.
    let mut intermediates = Vec::new();
    for authority in &mut root.certificate_authorities {
        let chain = &mut authority.cert_chain.certificates;
        if chain.is_empty() {
            return Err("Empty Fulcio authority chain".into());
        }
        let anchor = chain.pop().ok_or("Empty Fulcio authority chain")?;
        use x509_cert::der::Decode;
        let cert = x509_cert::Certificate::from_der(anchor.raw_bytes.as_bytes())
            .map_err(|e| e.to_string())?;
        let validity = cert.tbs_certificate.validity;
        let timestamp = |time: x509_cert::time::Time| {
            let seconds =
                i64::try_from(time.to_unix_duration().as_secs()).map_err(|e| e.to_string())?;
            jiff::Timestamp::from_second(seconds).map_err(|e| e.to_string())
        };
        let mut window = sigstore_types::TimeRange::new(
            timestamp(validity.not_before)?,
            Some(timestamp(validity.not_after)?),
        );
        if let Some(metadata) = authority.valid_for {
            window.start = window.start.max(metadata.start);
            if let Some(end) = metadata.end {
                window.end = Some(window.end.unwrap().min(end));
            }
        }
        if window.end.is_some_and(|end| end < window.start) {
            return Err("Invalid Fulcio authority validity window".into());
        }
        authority.valid_for = Some(window);
        intermediates.extend(chain.drain(..).map(|cert| cert.raw_bytes));
        chain.push(anchor);
    }
    let leaf = bundle
        .signing_certificate()
        .cloned()
        .ok_or("Sigstore requires a signing certificate")?;
    // Enforce the previous leaf key-usage policy. Signature and chain
    // verification remain entirely with the upstream verifier.
    use x509_cert::{
        der::Decode,
        ext::pkix::{BasicConstraints, KeyUsage},
        Certificate,
    };
    let cert = Certificate::from_der(leaf.as_bytes()).map_err(|e| e.to_string())?;
    let tbs = &cert.tbs_certificate;
    let is_ca = tbs
        .get::<BasicConstraints>()
        .map_err(|e| e.to_string())?
        .is_some_and(|(_, constraints)| constraints.ca);
    let can_sign = tbs
        .get::<KeyUsage>()
        .map_err(|e| e.to_string())?
        .is_some_and(|(_, usage)| usage.digital_signature());
    if is_ca || !can_sign {
        return Err("Sigstore requires a digital-signature end-entity certificate".into());
    }
    let mut certificates = match &bundle.verification_material.content {
        VerificationMaterialContent::X509CertificateChain { certificates } => certificates.clone(),
        VerificationMaterialContent::Certificate(_) => vec![X509Certificate::new(leaf)],
        _ => return Err("Sigstore requires a signing certificate".into()),
    };
    certificates.extend(intermediates.into_iter().map(X509Certificate::new));
    bundle.verification_material.content =
        VerificationMaterialContent::X509CertificateChain { certificates };
    // The original bundle was validated above. Use the chain representation
    // internally so the pinned intermediate participates in path validation.
    bundle.media_type = MediaType::Bundle0_2;
    let verifier = Verifier::new(&root).map_err(|e| e.to_string())?;
    let policy = VerificationPolicy::new(identity, issuer);
    let result = verifier
        .verify(data, &bundle, &policy)
        .map_err(|e| e.to_string())?;
    if !result.certificate_verified()
        || !result.sct_verified()
        || !result.tlog_verified()
        || !result.identity_policy_checked()
    {
        return Err("Sigstore verification did not establish all required guarantees".into());
    }
    Ok(())
}

#[cfg(not(feature = "sigstore"))]
fn verify_sigstore(_: &[u8], _: &[u8], _: &str, _: &str) -> Result<(), String> {
    Err("Sigstore verification requires the sigstore feature".into())
}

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
                verify_sigstore(data, signature, identity, issuer)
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

    #[cfg(feature = "sigstore")]
    const SIGSTORE_DATA: &[u8] = include_bytes!("../../tests/fixtures/sigstore-conformance/a.txt");
    #[cfg(feature = "sigstore")]
    const SIGSTORE_BUNDLE: &[u8] =
        include_bytes!("../../tests/fixtures/sigstore-conformance/happy-path-v0.3.sigstore.json");
    #[cfg(feature = "sigstore")]
    const SIGSTORE_IDENTITY: &str = "https://github.com/sigstore-conformance/extremely-dangerous-public-oidc-beacon/.github/workflows/extremely-dangerous-oidc-beacon.yml@refs/heads/main";
    #[cfg(feature = "sigstore")]
    const SIGSTORE_ISSUER: &str = "https://token.actions.githubusercontent.com";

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
    #[cfg(feature = "sigstore")]
    fn sigstore_verifies_offline_and_requires_matching_identity_and_data() {
        assert_eq!(
            verify_sigstore(
                SIGSTORE_DATA,
                SIGSTORE_BUNDLE,
                SIGSTORE_IDENTITY,
                SIGSTORE_ISSUER
            ),
            Ok(())
        );
        assert!(verify_sigstore(
            b"tampered",
            SIGSTORE_BUNDLE,
            SIGSTORE_IDENTITY,
            SIGSTORE_ISSUER
        )
        .is_err());
        assert!(verify_sigstore(
            SIGSTORE_DATA,
            SIGSTORE_BUNDLE,
            "https://example.invalid",
            SIGSTORE_ISSUER
        )
        .is_err());
        assert!(verify_sigstore(
            SIGSTORE_DATA,
            SIGSTORE_BUNDLE,
            SIGSTORE_IDENTITY,
            "https://example.invalid"
        )
        .is_err());
    }

    #[test]
    #[cfg(feature = "sigstore")]
    fn sigstore_rejects_corrupted_or_missing_evidence() {
        let original: serde_json::Value = serde_json::from_slice(SIGSTORE_BUNDLE).unwrap();
        // Corrupt only the certificate's issuer signature, keeping its DER
        // structure and key-usage extensions intact.
        let parsed =
            sigstore_types::Bundle::from_json(std::str::from_utf8(SIGSTORE_BUNDLE).unwrap())
                .unwrap();
        let mut certificate = parsed.signing_certificate().unwrap().as_bytes().to_vec();
        *certificate.last_mut().unwrap() ^= 1;
        let mut bundle = original.clone();
        bundle["verificationMaterial"]["certificate"]["rawBytes"] =
            serde_json::to_value(sigstore_types::DerCertificate::from_bytes(&certificate)).unwrap();
        let bytes = serde_json::to_vec(&bundle).unwrap();
        let error =
            verify_sigstore(SIGSTORE_DATA, &bytes, SIGSTORE_IDENTITY, SIGSTORE_ISSUER).unwrap_err();
        assert!(error.contains("chain"), "{error}");
        for pointer in [
            "/messageSignature/signature",
            "/verificationMaterial/certificate/rawBytes",
            "/verificationMaterial/tlogEntries/0/inclusionPromise/signedEntryTimestamp",
            "/verificationMaterial/tlogEntries/0/inclusionProof/rootHash",
        ] {
            let mut bundle = original.clone();
            let value = bundle.pointer_mut(pointer).unwrap().as_str().unwrap();
            let replacement = if value.starts_with('A') { "B" } else { "A" };
            let corrupted = format!("{replacement}{}", &value[1..]);
            *bundle.pointer_mut(pointer).unwrap() = corrupted.into();
            let bytes = serde_json::to_vec(&bundle).unwrap();
            assert!(
                verify_sigstore(SIGSTORE_DATA, &bytes, SIGSTORE_IDENTITY, SIGSTORE_ISSUER).is_err(),
                "{pointer}"
            );
        }
        for field in ["inclusionPromise", "inclusionProof", "integratedTime"] {
            let mut bundle = original.clone();
            bundle["verificationMaterial"]["tlogEntries"][0]
                .as_object_mut()
                .unwrap()
                .remove(field);
            let bytes = serde_json::to_vec(&bundle).unwrap();
            assert!(
                verify_sigstore(SIGSTORE_DATA, &bytes, SIGSTORE_IDENTITY, SIGSTORE_ISSUER).is_err(),
                "{field}"
            );
        }
        let mut bundle = original.clone();
        bundle["verificationMaterial"]["tlogEntries"][0]["integratedTime"] = "1".into();
        let bytes = serde_json::to_vec(&bundle).unwrap();
        assert!(
            verify_sigstore(SIGSTORE_DATA, &bytes, SIGSTORE_IDENTITY, SIGSTORE_ISSUER).is_err()
        );
        let mut bundle = original.clone();
        bundle["verificationMaterial"]["tlogEntries"][0]["inclusionProof"]["checkpoint"]
            ["envelope"] = "invalid checkpoint".into();
        let bytes = serde_json::to_vec(&bundle).unwrap();
        assert!(
            verify_sigstore(SIGSTORE_DATA, &bytes, SIGSTORE_IDENTITY, SIGSTORE_ISSUER).is_err()
        );
        let mut bundle = original;
        bundle["verificationMaterial"]["tlogEntries"] = serde_json::json!([]);
        let bytes = serde_json::to_vec(&bundle).unwrap();
        assert!(
            verify_sigstore(SIGSTORE_DATA, &bytes, SIGSTORE_IDENTITY, SIGSTORE_ISSUER).is_err()
        );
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
