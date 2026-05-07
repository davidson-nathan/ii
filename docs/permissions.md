# Permissions Guide

How ii handles permissions — which commands need `sudo`, which don't, and how modes differ.

## Quick Reference

| Command | Without `sudo` | With `sudo` |
| --- | --- | --- |
| `ii <native-pkg>` | ❌ | Installs via native package manager |
| `ii flatpak:<pkg>` | ✅ User Flatpak install | System Flatpak install |
| `ii git:<url>` | ✅ `~/.local/bin/` | `/usr/local/bin/` |
| `ii url:<url>` | ✅ `~/.local/bin/` | `/usr/local/bin/` |
| `ii appi:<url>` | ✅ `~/.local/share/ii/appimage/` | `/opt/ii/appimage/` |
| `ii deb:<pkg>` | ❌ (requires native PM) | Installs via native package manager |
| `ii rpm:<pkg>` | ❌ (requires native PM) | Installs via native package manager |
| `ii zst:<pkg>` | ❌ (requires native PM) | Installs via native package manager |
| `ii tar:<pkg>` | ✅ User directories | System directories |
| `ii remove <native>` | ❌ | Removes via native PM |
| `ii remove <pkg>` | ✅ Removes ii-managed packages | Removes from system dirs |
| `ii update` | ❌ (fails at native) | Updates all packages |
| `ii update git:` | ✅ | Updates in system dirs |
| `ii update tar:` | ✅ | Updates in system dirs |
| `ii update deb:` / `rpm:` | ❌ (requires makepkg + pacman -U) | System directories |
| `ii refresh` | ❌ (fails at native) | Refreshes all repos |
| `ii refresh deb:` / `rpm:` | ✅ Downloads metadata only | Same as user mode |
| `ii refresh tar:` | ✅ Downloads metadata only | Same as user mode |
| `ii ru` | ❌ (fails at native) | Refreshes + updates all |
| `ii ru git:` | ✅ | System directories |
| `ii ru tar:` | ✅ | System directories |
| `ii ru deb:` / `rpm:` | ❌ | Refreshes + updates |
| `ii search <pkg>` | ✅ Read-only | Same |
| `ii history` | ✅ `~/.local/share/ii/ii.db` | `/var/lib/ii/ii.db` |
| `ii cleanup` | ✅ `~/.cache/ii` | `/var/cache/ii` |
| `ii undo` / `ii redo` | ⚠️ Depends on operation | Same |
| `ii repo <action>` | ✅ `~/.config/ii/repos.d/` | `/etc/ii/repos.d/` |
| `ii tar <action>` | ✅ `~/.local/opt/ii-tar/` | `/usr/local/opt/ii-tar/` |
| `ii run <pkg>` | ✅ Runs from user paths | Same |
| `ii build <path>` | ✅ No root needed | Same |
| `ii` (no command) | ❌ (fails at native) | Refreshes + updates all |

## Package Categories

### Native Packages (apt, pacman, dnf)

Managed by the system package manager. **Always require `sudo`.** ii wraps the native commands directly.

### Flatpak Packages

Managed by **Flatpak's own** package system. ii delegates to the `flatpak` CLI. User vs system installation is Flatpak's concept, not ii's.

### ii-Managed Packages (Git, URL, AppImage, Tarball)

**Fully managed by ii** — download, extraction, symlinks, desktop entries, updates, removal. No external package manager involved. Works without `sudo` by default.

### Cross-Distro Packages (DEB, RPM, ZST)

**Installed via native package managers** — ii handles the conversion on Arch (internal PKGBUILD → `makepkg` → `pacman -U`), but the final installation always uses the system's native package manager. **Always requires `sudo`.** No slots support.

## How ii Determines Mode

| Condition | Mode |
| --- | --- |
| `--system` flag | System |
| `--user` flag | User |
| Running as root (`geteuid() == 0`) | System |
| Otherwise | User (default) |

## Mode Paths

| | User Mode | System Mode |
| --- | --- | --- |
| Config | `~/.config/ii` | `/etc/ii` |
| Cache | `~/.cache/ii` | `/var/cache/ii` |
| Data | `~/.local/share/ii` | `/var/lib/ii` |

## Install Paths

### User Mode

| Type | Binary | Data |
| --- | --- | --- |
| Git release / URL | `~/.local/bin/` | `~/.local/share/ii/apps/` |
| Tarball packages | `~/.local/bin/` | `~/.local/share/ii/apps/` |
| AppImage | `~/.local/bin/` | `~/.local/share/ii/appimage/` |
| Tarball tools | `~/.local/bin/` | `~/.local/opt/ii-tar/` |
| Flatpak | — | `~/.local/share/flatpak/` |
| Cross-distro (deb/rpm/zst) | ❌ Requires sudo | ❌ Requires sudo |

### System Mode

| Type | Binary | Data |
| --- | --- | --- |
| Git release / URL | `/usr/local/bin/` | `/opt/ii/apps/` |
| Tarball packages | `/usr/local/bin/` | `/opt/ii/apps/` |
| Cross-distro (deb/rpm/zst) | Package-defined | Package-defined (via native PM) |
| AppImage | `/usr/local/bin/` | `/opt/ii/appimage/` |
| Tarball tools | `/usr/local/bin/` | `/usr/local/opt/ii-tar/` |
| Flatpak | — | `/var/lib/flatpak/` |

## Type Filters

| Filter | Aliases | Target |
| --- | --- | --- |
| `sys:` | `system:`, `native:`, `apt:`, `dnf:`, `pac:`, `pacman:`, `zypper:`, `apk:` | Native packages |
| `deb:` | — | Cross-distro DEB |
| `rpm:` | — | Cross-distro RPM |
| `tar:` | `tarball:` | Cross-distro tarball |
| `zst:` | — | Cross-distro ZST |
| `git:` | — | Git releases |
| `url:` | — | URL installs |
| `appimage:` | `appi:` | AppImage |
| `flatpak:` | `fp:` | Flatpak |

## Shortcuts

Empty type selectors expand to `ii ru <type:>`:

| Shortcut | Expands To |
| --- | --- |
| `ii deb:` | `ii ru deb:` |
| `ii rpm:` | `ii ru rpm:` |
| `ii tar:` | `ii ru tar:` |
| `ii zst:` | `ii ru zst:` |
| `ii git:` | `ii ru git:` |
| `ii appimage:` | `ii ru appimage:` |
| `ii flatpak:` | `ii ru flatpak:` |
| `ii sys:` | `ii ru sys:` |
| `ii <package>` | `ii install <package>` |

## Common Workflows

```bash
# Full refresh + update
sudo ii ru

# Install native package
sudo ii install vim

# Install user-local tool (no sudo)
ii git:https://github.com/sharkdp/bat

# Install URL package (no sudo)
ii url:https://example.com/tool-1.0.tar.gz

# Update only git releases (no sudo)
ii update git:

# Refresh only DEB repos (no sudo)
ii refresh deb:

# Check what would change
ii update --dry-run
```

## Troubleshooting

**Permission denied on native packages** — always use `sudo ii <command>`.

**DEB/RPM update requires sudo on Arch** — the update uses `makepkg` + `pacman -U`.

**Mixed mode packages** — check installation location with `ii history`.

---

<div align="center">

**[← Display & Themes](display.md)** · **[↑ Documentation](../README.md)**

</div>
