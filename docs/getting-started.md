# Getting Started

Install ii and run your first package in under two minutes.

## 1. Install ii

Download a pinned release (not unpinned `main`):

```bash
curl -fsSL -o install.sh \
  https://github.com/nathansandev/ii/releases/latest/download/install.sh
```

Optionally verify with cosign (see [SECURITY.md](../SECURITY.md) for details):

```bash
cosign verify-blob \
  --certificate-identity-regexp 'https://github.com/nathansandev/ii/\.github/workflows/release\.yml@.*' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate SHA256SUMS.pem \
  --signature SHA256SUMS.sig \
  SHA256SUMS
```

Then install:

```bash
sudo bash install.sh
```

Verify:

```bash
ii -V
```

## 2. Install a native package

```bash
ii htop
```

This uses your distro's package manager (apt, pacman, dnf, zypper, or apk).

## 3. Install from a GitHub release

```bash
ii git:https://github.com/sharkdp/bat
```

ii detects your architecture and libc, picks the right release asset, downloads, extracts, links to `~/.local/bin/`, and records the operation for undo.

## 4. Install a Flatpak

```bash
ii fpk:com.spotify.Client
```

Delegates to Flatpak. Without `sudo`, it installs in user mode.

## 5. Try slots (side-by-side versions)

```bash
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii run lazygit              # default
ii run lazygit@v0.60        # named slot
```

## 6. See what you have

```bash
ii list
ii list --slots
ii history
```

## 7. Uninstall ii

```bash
ii self-uninstall            # Remove binary, man page, and completions
ii self-uninstall --purge    # Also remove configuration and data
```

If the binary itself is broken, use `install.sh --uninstall` or `make uninstall`.

## Next steps

- [Command reference](reference/commands.md): full CLI with every option
- [Guides](guides/): deep dives by source type (git, tar, URL, AppImage, cross-distro)
- [Configuration](reference/configuration.md): themes, cache TTLs, repos, app hooks
- [Permissions](reference/permissions.md): when you need `sudo` and where files land

Last reviewed: 2026-07-29

## 8. Inspect and update ii

```bash
ii self-info --json
ii update ii --check
ii --dry-run update ii
ii update ii
ii self-rollback --dry-run
ii self-rollback
```

Standalone installs record a receipt beside the executable. Updates require a matching receipt and write a verified previous binary beside it. System installations require write access to the installation directory. Inspect the selected executable before using sudo, and use its absolute path to avoid selecting another copy.

Source-wide updates skip ii. Package-manager installations should be upgraded with their owning manager. Older installations without a receipt require a verified reinstall. Development builds are never automatically replaced.

Use `ii self-uninstall` to remove the selected standalone installation. The optional `--purge` previews user data removal and refuses when another copy is found on PATH. System data remains untouched. If an updated binary cannot start, preserve the current files and restore the verified `.ii-previous` binary and `.ii-previous.json` receipt to `ii` and `.ii-install.json` in the same directory using the appropriate owner account.
