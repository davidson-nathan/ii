# Getting Started

Install ii, try a package, and learn how to inspect your installations.

## 1. Install ii

Download the appropriate package from the
[latest release](https://github.com/davidson-nathan/ii/releases/latest).
Verify the package against the signed `SHA256SUMS` manifest using the public
key described in [Signing and verification](signing-keys.md).

Install the verified package using your distribution's package manager. For
example, on Debian or Ubuntu, replace the filename with the downloaded package.

```bash
sudo apt install ./ii-v0.2.0-amd64-debian.deb
```

Alternatively, build from source.

```bash
git clone https://github.com/davidson-nathan/ii.git
cd ii
cargo build --release --locked
./target/release/ii --version
```

For a portable installation, verify and extract the Linux archive and place
`ii` in a directory on your `PATH`. Check the installed version with
`ii --version`.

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
ii update --all --check
ii update ii --check
ii --dry-run update ii
```

Run `ii update --all` as your normal user to update all eligible sources,
including standalone installations with a matching receipt. Use
`ii update ii` for a standalone-only update. Package-manager installations
are updated through their package manager.

After updating, use ii normally. Supported databases are upgraded when opened,
unless held after a downgrade. Databases from before v0.2.0 are unsupported. Back up important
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
