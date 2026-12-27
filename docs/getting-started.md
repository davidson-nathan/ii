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

### Install a pinned release

Download the installer from the release you intend to use, review it and
run it with that tag. The published installer verifies its pinned archive
and the signed release manifest automatically.

```bash
RELEASE=v0.1.8
curl -fsSL -o install.sh "https://github.com/nathansandev/ii/releases/download/$RELEASE/install.sh"
less install.sh
bash install.sh "$RELEASE"
```

The installer itself must come from a trusted source. See
[Signing and verification](signing-keys.md) for release signing details.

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

After updating, use ii normally. It upgrades the selected database when it opens
it, unless the database was held after a downgrade. Back up important
databases before updating. To inspect available databases, run `ii db list`.
For an optional preview of schema changes, run
`ii db upgrade --all --dry-run`. See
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
