# Permissions

Which commands need `sudo`, user vs system mode, and install paths.

## Quick reference

| Command | Without `sudo` | With `sudo` |
| --- | --- | --- |
| `ii <native-pkg>` | No | Native package manager |
| `ii fpk:<pkg>` | User Flatpak | System Flatpak |
| `ii git:<url>` | `~/.local/bin/` | `/usr/local/bin/` |
| `ii url:<url>` | `~/.local/bin/` | `/usr/local/bin/` |
| `ii app:<url>` | `~/.local/share/ii/appimage/` | `/opt/ii/appimage/` |
| `ii deb:` / `rpm:` / `zst:` | Managed extract for foreign formats | Via native package manager |
| `ii tar:<pkg>` | User directories | System directories |
| `ii remove <native>` | No | Via native PM |
| `ii remove <pkg>` | ii-managed packages | System directories |
| `ii update` | Needs root | Native system only |
| `ii update --all` | Needs root before any update starts | Every source |
| `ii update --check` | Read-only; reflects last refresh | Same |
| `ii update git:` / `tar:` / `app:` / `fpk:` | Yes | System dirs when root |
| `ii update deb:` / `rpm:` | No (makepkg + pacman -U on Arch) | System |
| `ii refresh` | ii repos (deb/rpm/tar/zst); skips native | ii repos + native PM |
| `ii refresh deb:` / `rpm:` / `tar:` | Metadata download only | Same |
| `ii refresh sys:` | Needs root | Native PM cache |
| `ii update --refresh` | Needs root | Refresh + native update |
| `ii update --all --refresh` | Needs root before any update starts | Refresh + every source |
| `ii search` / `ii list` | Read-only | Same |
| `ii history` | `~/.local/share/ii/ii.db` | `/var/lib/ii/ii.db` |
| `ii cleanup` | `~/.cache/ii` | `/var/cache/ii` |
| `ii undo` / `ii redo` | Depends on original op | Same |
| `ii repo <action>` | `~/.config/ii/repos.d/` | `/etc/ii/repos.d/` |
| `ii tool <action>` | `~/.local/opt/ii-tar/` | `/usr/local/opt/ii-tar/` |
| `ii run` / `ii build` | Yes | Same |
| `ii` (no args) | Prints help only | Prints help only |

## Package categories

| Category | Examples | Sudo | Notes |
| --- | --- | --- | --- |
| **Native** | apt, pacman, dnf | Always | ii shells out to the host PM |
| **Flatpak** | `fpk:` | Optional | User vs system is Flatpak's model |
| **ii-managed** | git, url, app, tar | No by default | Download, extract, link, history |
| **Cross-format** | deb, rpm, zst | Host format: always; foreign: managed extract | Host format via native PM; foreign under `/opt/ii/apps` / `~/.local/share/ii/apps`; no slots |

On Arch, DEB/RPM conversion uses an internal PKGBUILD, then `makepkg` + `pacman -U`. Still requires root. Foreign formats off Arch (for example DEB on Fedora, RPM on Debian, ZST anywhere non-Arch) are extracted into an ii-managed directory without maintainer scripts and need no sudo.

## Mode selection

| Condition | Mode |
| --- | --- |
| `--system` | System |
| `--user` | User |
| Running as root | System |
| Otherwise | User (default) |

Host-format DEB/RPM/ZST installs always need system-wide mode. Foreign formats off Arch use the managed extract path and follow user/system mode. User mode is for Flatpak, AppImage, tarball, git, URL, and build.

## Paths

| | User mode | System mode |
| --- | --- | --- |
| Config | `~/.config/ii` | `/etc/ii` |
| Cache | `~/.cache/ii` | `/var/cache/ii` |
| Data | `~/.local/share/ii` | `/var/lib/ii` |

### Install locations

| Type | User binary / data | System binary / data |
| --- | --- | --- |
| Git / URL / tarball packages | `~/.local/bin/` · `~/.local/share/ii/apps/` | `/usr/local/bin/` · `/opt/ii/apps/` |
| AppImage | `~/.local/bin/` · `~/.local/share/ii/appimage/` | `/usr/local/bin/` · `/opt/ii/appimage/` |
| Tarball tools (`ii tar`) | `~/.local/bin/` · `~/.local/opt/ii-tar/` | `/usr/local/bin/` · `/usr/local/opt/ii-tar/` |
| Flatpak | `~/.local/share/flatpak/` | `/var/lib/flatpak/` |
| Cross-format | Host format via native PM (sudo); foreign formats extract-managed | `/opt/ii/apps/<name>/<version>` (system) · `~/.local/share/ii/apps/<name>/<version>` (user) |

## Type filters

Canonical empty selectors expand to `ii update --refresh <type>:`:

| Filter | Meaning |
| --- | --- |
| `sys:` | Native packages |
| `deb:` / `rpm:` / `zst:` | Cross-format |
| `tar:` | Tarball repos |
| `git:` | Git releases |
| `app:` | AppImage |
| `fpk:` | Flatpak |

`ii <package>` expands to `ii install <package>`.

## Common workflows

```bash
sudo ii update --all --refresh       # Full refresh + update
sudo ii install vim                 # Native package
ii git:https://github.com/sharkdp/bat
ii url:https://example.com/tool-1.0.tar.gz
ii update git:                      # No sudo
ii refresh                          # ii repos, no sudo
ii refresh rpm:                     # RPM ii repos only, no sudo
ii refresh deb:                     # DEB metadata only, no sudo
sudo ii refresh sys:                # native PM only
ii update --check                    # Read-only; reflects last refresh
ii update --refresh --check          # refresh metadata, then check
```

## Troubleshooting

- **Permission denied on native packages**: use `sudo ii <command>`.
- **DEB/RPM update on Arch**: needs `sudo` (`makepkg` + `pacman -U`).
- **Mixed modes**: check install location with `ii history`.

---

| Previous | Next |
| :--- | ---: |
| [Display and themes](display.md) | [Cross-distro installation](../guides/cross-install.md) |

Last reviewed: 2026-08-13
