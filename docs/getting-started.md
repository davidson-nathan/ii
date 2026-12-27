# Getting Started

Install ii, try a package, and learn how to inspect your installations.

## 1. Install ii

Install the latest release system-wide. Run the command as your normal user;
the installer may request sudo access to write to `/usr/local/bin`.

```bash
curl -fsSL https://github.com/nathansandev/ii/releases/latest/download/install.sh | bash
```

For a user-local installation without sudo, use

```bash
curl -fsSL https://github.com/nathansandev/ii/releases/latest/download/install.sh | bash -s -- --install-dir "$HOME/.local/bin"
```

For user-local installs, add `~/.local/bin` to your `PATH`. Check the version
with `ii --version`.

### Verify a pinned release

To verify the installer itself, choose a release tag and download all files
from that same release. Replace the tag below with the release you intend to use.

```bash
RELEASE=vX.Y.Z
BASE="https://github.com/nathansandev/ii/releases/download/$RELEASE"
curl -fsSL -o install.sh "$BASE/install.sh"
curl -fsSL -o SHA256SUMS "$BASE/SHA256SUMS"
curl -fsSL -o SHA256SUMS.sig "$BASE/SHA256SUMS.sig"
curl -fsSL -o SHA256SUMS.pem "$BASE/SHA256SUMS.pem"
cosign verify-blob \
  --certificate-identity-regexp 'https://github.com/nathansandev/ii/\.github/workflows/release\.yml@.*' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate SHA256SUMS.pem --signature SHA256SUMS.sig SHA256SUMS
awk '$2 == "install.sh" { print }' SHA256SUMS | sha256sum --check
```

Continue only if both verification commands succeed. Review the script, then
run `bash install.sh "$RELEASE"`. Cosign must be installed for this verification
step. A checksum alone cannot establish the publisher's identity.

## 2. Install a native package

```bash
sudo ii install htop
```

This uses your distribution's package manager. Review its transaction before
confirming.

## 3. Install from a GitHub release

```bash
ii git:https://github.com/sharkdp/bat
```

ii selects a release asset for your platform and installs it for the current
user. If no matching checksum is published, supply a trusted digest with
`--checksum <sha256>`. Ensure `~/.local/bin` is on your `PATH`.

## 4. Install a Flatpak

```bash
ii fpk:com.spotify.Client
```

Flatpak must be installed and its source configured. Without sudo, ii uses
user mode.

## 5. Try a named slot

A slot keeps a version alongside other installations. This example installs
only the named slot.

```bash
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii run lazygit@v0.60
```

The same checksum requirement applies to Git assets.

## 6. Inspect and update

```bash
ii list
ii list --slots
ii history
ii self-info --json
ii update ii --check
ii --dry-run update ii
```

Standalone installations with a matching receipt can be updated with
`ii update ii`. Update package-manager installations through their package
manager.

Back up the selected database before updating. See
[Database management](guides/database-management.md) for migration and recovery.
To restore the previous standalone binary, run `ii self-rollback --dry-run`
before `ii self-rollback`.

## 7. Uninstall ii

```bash
ii self-uninstall --dry-run
ii self-uninstall
```

To include user data, preview with `ii self-uninstall --purge --dry-run`.
Purging is refused if another copy of ii is on `PATH`.

## Next steps

- [Command reference](reference/commands.md)
- [All guides](README.md)
- [Configuration](reference/configuration.md)
- [Permissions](reference/permissions.md)
- [Signing and verification](signing-keys.md)
