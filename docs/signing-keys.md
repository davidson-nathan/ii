# Signing and Verification

Use a SHA-256 digest from a trusted source to verify downloads.

## Verify a download

For a direct URL or AppImage, replace the example URL and set `SHA256` to the trusted digest for that specific file before installing:

```bash
ii url:https://example.com/tool.tar.gz --checksum "$SHA256"
ii app:https://example.com/tool.AppImage --checksum "$SHA256"
```

Set `SHA256` separately for each file. Updates to AppImages also require the digest of
the new artifact. Direct URL installations have no automatic update channel.

For unsigned third-party Git releases, supply a trusted digest using
`--checksum`. Obtain it through an independent trusted channel. Checksums
published beside an archive alone do not authenticate the publisher.
The deprecated `--insecure` option no longer bypasses this requirement.

## ii releases

The installer and self-updater require an Ed25519 signature on SHA256SUMS.
Verification uses the public key embedded in ii. Users need no Cosign or
additional cryptographic tools. The published installer contains hashes of
its release archives to establish trust before running the verifier.

Release maintainers must configure the protected GitHub Actions secret
`II_SIGNING_KEY` with the PEM private key corresponding to the public key
in `src/release_verify.rs`. Keep the key outside the repository. The release
workflow rejects a mismatched key. Rotate keys through a reviewed release
that trusts the replacement before changing the signer.

The signed message consists of the ASCII bytes `ii-release-v1`, a NUL,
the exact release tag, another NUL and the exact SHA256SUMS bytes.
The detached signature is 64 raw bytes in SHA256SUMS.ed25519.

## Third-party release signatures

Set `II_RELEASE_SIGNING_KEY` to a trusted file containing a 64-digit hex
Ed25519 public key. Git releases must then publish SHA256SUMS and
SHA256SUMS.ed25519 using the same message format and a tag beginning with v.
Missing or invalid signatures stop installation. Without this setting,
provide a trusted checksum explicitly.

## AppImage signatures

Set `II_APPIMAGE_SIGNING_KEY` to a trusted file containing a 64-digit hex
Ed25519 public key. Configured verification requires a type 2 AppImage with
a raw 64-byte Ed25519 signature in .sha256_sig, padded with zero bytes.
Sign the raw SHA-256 digest of the file with .sha256_sig and .sig_key
sections zeroed. Legacy PGP signatures are rejected under this policy.
A checksum is still required for remote AppImages.

## Repository keys

```bash
ii key list
ii key remove <repository-name>
```

Run these commands in the same user or system context used to add the
repository. If a key is compromised, remove the affected repository and key.
Verify the replacement fingerprint through the operator's trusted channel
before adding the repository again with `--key-url`.

To block a key, create `blocked-fingerprints` in the keyring directory
(normally `~/.config/ii/keyrings`). Add one full fingerprint per line.
Verification rejects a matching fingerprint even when the key remains in
a keyring. Restrict write access to the account that manages the keys.

A bad, expired, revoked or blocked signature stops metadata verification.
The detached signature is used only when InRelease is absent. Adding a
repository with `--no-key` skips the key requirement and carries a security
risk.

Use `ii history show <id>` to inspect recorded checksums and signing key
fingerprints when available.
