# Repository signing keys

List stored repository keys with `ii key list`. Remove the key for a
repository with `ii key remove <repository-name>`. Run the command in the
same user or system context used to add the repository.

If a signing key is compromised, remove it and disable the affected repository
until its replacement has been independently verified. Obtain the replacement
key URL and fingerprint from the repository operator through a trusted channel
before adding the repository again with `--key-url`.

For additional protection, create a file named `blocked-fingerprints` in
the keyring directory (normally `~/.config/ii/keyrings`). Put one full signing
key fingerprint per line. Verification rejects a matching fingerprint even
if the key is still in a keyring. Restrict write access to this directory to
the account managing the repository. System installations should protect their
system keyring directory with root ownership.

A bad, expired, revoked, or blocked signature stops metadata verification.
The detached signature fallback is used only when InRelease is absent.
A repository explicitly configured with `--no-key` does not provide signature
verification and should only be used when its trust implications are understood.

## Artifact verification

Direct URL and AppImage downloads require `--checksum <SHA256>` on install
and update. Git releases can also provide a matching `.sha256`,
`SHASUMS256.txt`, `SHA256SUMS`, or `CHECKSUMS` asset. A checksum obtained
from the same release protects against corruption and mismatched assets.
For independent verification, obtain the expected digest through a trusted
channel and pass it explicitly.

Use `--insecure` to allow an artifact when no checksum is available. An
explicit checksum is still checked when this flag is present. Repository
packages with a verified checksum continue to be checked.

To verify embedded type 2 AppImage signatures, set
`II_APPIMAGE_SIGNING_KEY` to the absolute path of a trusted binary GPG
keyring. Signed images are verified against that keyring when configured.
Unsigned images still require a checksum unless verification is explicitly
disabled. The embedded key is never treated as a trust anchor.

Use `ii history show <id>` to inspect recorded checksums and signing key
fingerprints when available.

Last reviewed: 2026-12-27
