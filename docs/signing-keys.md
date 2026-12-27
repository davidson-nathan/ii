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

Git releases can supply a matching `.sha256`, `SHASUMS256.txt`, `SHA256SUMS`,
or `CHECKSUMS` asset. If no matching checksum is available, pass
`--checksum <sha256>` explicitly. The `--insecure` option permits downloads
without an available checksum. An explicitly supplied checksum is still
checked when this option is present.

## AppImage signatures

To verify embedded type 2 AppImage signatures, set
`II_APPIMAGE_SIGNING_KEY` to the absolute path of a trusted binary GPG
keyring. The embedded key is never used as a trust anchor. A checksum is still
required for a remote AppImage unless verification is explicitly disabled.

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
