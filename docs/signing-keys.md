# Signing and Verification

ii verifies downloaded packages before installation. When a source does not
provide a checksum, supply a SHA-256 digest obtained from a trusted channel.

## Verify a download

Set `SHA256` to the trusted digest for the specific file before installing.

```bash
ii url:https://example.com/tool.tar.gz --checksum "$SHA256"
ii app:https://example.com/tool.AppImage --checksum "$SHA256"
```

AppImage updates also require the digest for the new file. Direct URL
installations have no automatic update channel.

## Adaptive verification

By default, ii accepts a matching SHA-256 digest and warns when it cannot
authenticate the publisher. A checksum from the same release helps detect
corruption. Obtain the digest independently or trust the publisher for
stronger assurance.

| Source | Verification |
| --- | --- |
| GitHub and GitLab | ii uses available release checksums or a trusted publisher signature. Supply a digest if none is available. |
| Direct URL and remote AppImage | Supply a digest for each version. |
| Tarball | ii uses repository metadata when available. Otherwise, supply a digest. |
| Native and Flatpak | The package manager handles verification. |

## Trust a publisher

Obtain the publisher's public key or signing identity through a trusted
channel. Check the displayed fingerprint or identity before confirming.

```bash
ii trust add github.com/owner/tool --key ./publisher.pub
ii trust add https://downloads.example.org/tool/ --key ./publisher.asc
ii trust add github.com/owner/other --identity "$IDENTITY" --issuer "$ISSUER"
ii trust list
ii trust show github.com/owner/tool
```

Adaptive mode requires a valid signature for publishers you trust. To require
trusted signatures for all third-party publishers, use `ii trust mode strict`.
Use `ii trust mode adaptive` to restore the default.

To rotate a key, add its replacement first. Use the identifier shown by
`ii trust list` to revoke the old key.

```bash
ii trust revoke github.com/owner/tool "$FINGERPRINT"
ii trust remove github.com/owner/tool
```

Revoking the last key blocks the publisher. Removing the publisher's trust
restores the default policy.

### Sigstore

Sigstore verification requires a build with the `sigstore` feature. Inspect
or refresh its trust cache with `ii trust status` and `ii trust refresh`.
Set `II_SIGSTORE_OFFLINE=1` to verify without network access. Offline mode
uses cached trust metadata or the embedded snapshot when no cache exists.
Invalid or expired cached metadata is rejected.

## Repository keys

```bash
ii key list
ii key remove <repository-name>
```

Run these commands in the same user or system context used to add the
repository. If a key is compromised, remove the affected repository and key.
Verify the replacement fingerprint with the repository operator before adding
the repository again.

To block a fingerprint, add it to `blocked-fingerprints` in the keyring
directory, normally `~/.config/ii/keyrings`, one full fingerprint per line.

## Skip checks for one command

**Warning** — `--insecure` skips third-party checksums and publisher signatures,
including strict mode. It can install altered files. It cannot be combined
with `--checksum` and does not disable official ii or package-manager checks.

## ii releases

Self-updates verify the signed checksum manifest using the public key embedded
in ii. No additional signing tools are required.

## Additional signature settings

For existing setups, `II_RELEASE_SIGNING_KEY` and
`II_APPIMAGE_SIGNING_KEY` accept paths to trusted public keys. AppImages still
require a checksum. `II_SIGNATURE_POLICIES` accepts a path to a local JSON
file defining publisher policies. Keep policy files and keys in a trusted
location. A publisher policy takes precedence for matching third-party downloads.

For example, a policy file can contain the following array. Use a distinct
HTTPS prefix ending in a slash for each publisher.

```json
[
  {
    "prefix": "https://downloads.example.org/tool/",
    "format": "minisign",
    "key": "/home/user/.config/ii/keys/tool.pub"
  }
]
```
