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

## Adaptive verification

By default, ii accepts a third-party download with a matching SHA-256 digest
and warns when it cannot authenticate the publisher. A checksum supplied by
the same release protects against corruption. It cannot independently
establish who published the file. Use an independently obtained digest
with `--checksum` for stronger assurance.

| Source | Default checksum and signature behavior |
| --- | --- |
| GitHub and GitLab | Use a matching signed manifest for trusted publishers, otherwise discover the GitHub SHA-256 asset digest, a file-specific .sha256 or a named checksum manifest. Supply a digest if none is available. |
| Direct URL and remote AppImage | Supply the SHA-256 for each version. Configured signatures also apply to cached downloads. |
| Tarball | Use repository metadata when available or supply the digest. Verify configured detached signatures before extraction. |
| Native and Flatpak | The system package manager or Flatpak handles verification. |

### Trust a publisher

```bash
ii trust add github.com/owner/tool --key ./publisher.pub
ii trust add https://downloads.example.org/tool/ --key ./publisher.asc
ii trust add github.com/owner/other --identity "$IDENTITY" --issuer "$ISSUER"
ii trust list
ii trust show github.com/owner/tool
ii trust mode strict
ii trust mode adaptive
```

Check the displayed key file SHA-256 or identity through a separate trusted
channel before confirming. The active configuration directory stores
`trust.toml` and copies of public keys under `publisher-keys/`. System
entries in `/etc/ii` take precedence. Strict mode requires a trusted signature
even for new publishers. Adaptive mode requires one as soon as you add trust.
Missing, invalid or unexpected signatures then stop ordinary installs and updates.

To rotate keys, add the replacement first. Use the exact identifier shown by
`ii trust list` to revoke the old key. Revoking the last trusted key blocks
the publisher. Removing trust entirely returns the publisher to the default
policy.

```bash
ii trust revoke github.com/owner/tool "$FINGERPRINT"
ii trust remove github.com/owner/tool
```

### Skip checks for one command

**Warning** — `--insecure` (alias `--skip-verification`) skips both artifact
checksums and publisher signatures, including configured trust and strict
mode. It can install altered files. It applies to all third-party targets
of that invocation. Do not combine it with `--checksum`. It never changes
stored trust, HTTPS requirements, extraction safeguards, official ii
self-verification or the underlying package manager's own checks.

```bash
ii git:https://github.com/owner/tool --insecure
ii url:https://example.org/tool.tar.gz --insecure
ii app:https://example.org/tool.AppImage --insecure
ii tar:tool --insecure
```

## ii releases

The self-updater requires an Ed25519 signature on SHA256SUMS.
Verification uses the public key embedded in ii. Users need no Cosign or
additional cryptographic tools for self-updates. Releases contain native
packages and binary archives, along with the signed checksum manifest.

## Third-party release signatures

Set `II_RELEASE_SIGNING_KEY` to a trusted file containing a 64-digit hex
Ed25519 public key. Missing or invalid release signatures stop installation.
Without this setting, the adaptive policy applies.

## AppImage signatures

Set `II_APPIMAGE_SIGNING_KEY` to a trusted file containing a 64-digit hex
Ed25519 public key. For an embedded armored OpenPGP signature, supply the
trusted OpenPGP public certificate instead. A checksum is still required for
remote AppImages.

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

## Publisher policies for third-party signatures

Set `II_SIGNATURE_POLICIES` to the path of a local JSON file containing
an array of publisher policies. Store the file and public keys in a trusted
location. Obtain keys and identities independently of the download.

```json
[
  {
    "prefix": "https://github.com/example/tool/releases/download/",
    "format": "minisign",
    "key": "/home/user/.config/ii/keys/tool.pub"
  },
  {
    "prefix": "https://downloads.example.org/project/",
    "format": "gpg",
    "key": "/home/user/.config/ii/keys/project.asc"
  },
  {
    "prefix": "https://github.com/example/other/releases/download/",
    "format": "sigstore",
    "identity": "https://github.com/example/other/.github/workflows/release.yml@refs/heads/main",
    "issuer": "https://token.actions.githubusercontent.com"
  }
]
```

Prefixes must be HTTPS URLs ending in a slash. Overlapping matches fail
verification. Use a distinct prefix per publisher.

For Git releases the policy verifies a checksum manifest or a detached
signature over the selected file. The selected archive must match the signed
manifest when one is used. Cached downloads are checked again. A missing or
invalid configured signature stops installation. A trusted checksum remains
required for direct downloads.

Official ii releases always use the embedded ii key. Native packages and
Flatpaks continue to use their package manager policies. The existing
`II_RELEASE_SIGNING_KEY` and `II_APPIMAGE_SIGNING_KEY` options retain their
separate Ed25519 formats. A publisher policy takes precedence for matching
third-party downloads.
