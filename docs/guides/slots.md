# Slots & Version Management

Keep multiple versions of the same package installed side-by-side.

## Install with Slot

```bash
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61
ii appi:https://example.com/app.AppImage --slot stable
ii url:https://example.com/app-1.0.tar.gz --slot v1
```

Without `--slot`, ii uses the `default` slot.

## Run with Slot

```bash
ii run lazygit           # default slot
ii run lazygit@v0.60     # specific slot
ii run lazygit --slot v0.60  # equivalent
```

Both `@` syntax and `--slot` flag work.

## Remove with Slot

```bash
ii remove lazygit@v0.60      # specific slot
ii remove lazygit --all-slots  # all versions
```

## Naming Rules

| Slot | Launcher Name | Example |
| --- | --- | --- |
| `default` | `<package>` | `lazygit` |
| Named | `<package>-<slot>` | `lazygit-v0.60` |

Slot names must contain only alphanumeric characters, dashes, underscores, and dots. `default` is reserved.

## Source Support

| Source | Slots Supported |
| --- | --- |
| Git releases (tar/AppImage assets) | ✅ |
| URL installs | ✅ |
| AppImage | ✅ |
| Tarball packages | ✅ |
| Native packages | ❌ |
| Flatpak | ❌ |
| Cross-distro (deb/rpm/zst) | ❌ |
| Git releases (deb/rpm assets) | ❌ |

> **Why no slots for cross-distro?** Cross-distro packages are installed via native package managers (apt, dnf, pacman) which don't support slots. Even on Arch where ii converts DEB/RPM to .pkg.tar.zst, the final installation uses `pacman -U`, which only allows one version per package.

If a source doesn't support slots, ii returns a validation error.

## Listing Slots

```bash
# List all packages with slot info
ii list --slots

# List specific package
ii list --name lazygit --slots
```

---

<div align="center">

**[← AppImage](appimage.md)** · **[Repository Management →](repo-management.md)**

</div>
