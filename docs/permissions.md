# Permissions Guide

This document describes how `ii` handles permissions for every command — commands requiring `sudo` privileges, those that work without elevated access, and how behavior differs between user and system modes.

## Quick Reference

| Command | User Mode | System Mode (with `sudo`) |
|---------|-----------|--------------------------|
| **Install** | | |
| `ii install <native>` / `ii i <native>` | ❌ Requires `sudo` | Installs via native package manager |
| `ii install flatpak:<pkg>` / `ii i flatpak:<pkg>` | ✅ Flatpak user installation | Flatpak system installation |
| `ii install git:<url>` / `ii i git:<url>` | ✅ User directories (`~/.local/bin/`) | System directories (`/usr/local/bin/`) |
| `ii install appimage:<url>` / `ii i appimage:<url>` | ✅ User directories (`~/.local/share/ii/appimage/`) | System directories (`/opt/ii/appimage/`) |
| `ii install deb:<pkg>` / `ii i deb:<pkg>` | ✅ User directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| `ii install rpm:<pkg>` / `ii i rpm:<pkg>` | ✅ User directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| `ii install tar:<pkg>` / `ii i tar:<pkg>` | ✅ User directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| **Remove** | | |
| `ii remove <native>` / `ii rm <native>` | ❌ Requires `sudo` | Removes via native package manager |
| `ii remove flatpak:<pkg>` / `ii rm flatpak:<pkg>` | ✅ Removes from user Flatpak | Removes from system Flatpak |
| `ii remove <pkg>` / `ii rm <pkg>` | ✅ Removes from user directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | Removes from system directories (`/usr/local/bin/`) |
| **Update** (no refresh) | | |
| `ii update` / `ii u` | ❌ Requires `sudo` (fails at native) | Updates all packages |
| `ii update sys:` / `ii u sys:` | ❌ Requires `sudo` | Updates via native package manager |
| `ii update git:` / `ii u git:` | ✅ Updates git releases (`~/.local/bin/`) | System directories (`/usr/local/bin/`) |
| `ii update tar:` / `ii u tar:` | ✅ Updates tarball packages (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| `ii update zst:` / `ii u zst:` | ✅ Updates zst packages (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| `ii update appimage:` / `ii u appimage:` | ✅ Updates AppImage packages (`~/.local/share/ii/appimage/`) | System directories (`/opt/ii/appimage/`) |
| `ii update flatpak:` / `ii u flatpak:` | ✅ Updates Flatpak packages | Same as user mode |
| `ii update deb:` / `ii u deb:` | ❌ Requires `sudo` (makepkg + `pacman -U`) | System directories |
| `ii update rpm:` / `ii u rpm:` | ❌ Requires `sudo` (makepkg + `pacman -U`) | System directories |
| **Refresh** (no update) | | |
| `ii refresh` / `ii r` | ❌ Requires `sudo` (fails at native) | Refreshes all repositories |
| `ii refresh sys:` / `ii r sys:` | ❌ Requires `sudo` | Refreshes native PM cache only |
| `ii refresh deb:` / `ii r deb:` | ✅ Refreshes DEB repositories only | Same as user mode |
| `ii refresh rpm:` / `ii r rpm:` | ✅ Refreshes RPM repositories only | Same as user mode |
| `ii refresh tar:` / `ii r tar:` | ✅ Refreshes tarball repositories only | Same as user mode |
| `ii refresh zst:` / `ii r zst:` | ✅ Refreshes zst repositories only | Same as user mode |
| **Refresh + Update** | | |
| `ii ru` | ❌ Requires `sudo` (fails at native refresh) | Refreshes all, then updates all |
| `ii ru sys:` | ❌ Requires `sudo` | Refreshes native, updates native |
| `ii ru deb:` | ❌ Requires `sudo` (makepkg + `pacman -U`) | Refreshes DEB repos, updates DEB packages |
| `ii ru rpm:` | ❌ Requires `sudo` (makepkg + `pacman -U`) | Refreshes RPM repos, updates RPM packages |
| `ii ru tar:` | ✅ Refreshes tar repos, updates tar packages | System directories |
| `ii ru zst:` | ✅ Refreshes zst repos, updates zst packages | System directories |
| `ii ru git:` | ✅ Updates git packages (no repo refresh needed) | System directories |
| `ii ru appimage:` | ✅ Updates AppImage packages (no repo refresh needed) | System directories |
| `ii ru flatpak:` | ✅ Updates Flatpak packages (no repo refresh needed) | Same as user mode |
| **Shortcuts** (expand to `ii ru <type:>`) | | |
| `ii deb:` | ❌ Requires `sudo` | Same as `ii ru deb:` |
| `ii rpm:` | ❌ Requires `sudo` | Same as `ii ru rpm:` |
| `ii tar:` | ✅ | Same as `ii ru tar:` |
| `ii zst:` | ✅ | Same as `ii ru zst:` |
| `ii git:` | ✅ | Same as `ii ru git:` |
| `ii appimage:` | ✅ | Same as `ii ru appimage:` |
| `ii flatpak:` | ✅ | Same as `ii ru flatpak:` |
| `ii sys:` | ❌ Requires `sudo` | Same as `ii ru sys:` |
| **Other Commands** | | |
| `ii search <pkg>` / `ii s <pkg>` | ✅ Searches all sources | Same as user mode |
| `ii history` / `ii h` | ✅ `~/.local/share/ii/ii.db` | `/var/lib/ii/ii.db` |
| `ii cleanup` | ✅ `~/.cache/ii` | `/var/cache/ii` |
| `ii undo` / `ii redo` | ⚠️ Depends on operation | Same as user mode, native requires `sudo` |
| `ii repo <action>` | ✅ `~/.config/ii/` | `/etc/ii/` |
| `ii version` / `ii v` | ✅ Displays version | Same as user mode |
| `ii build` | ✅ Builds without root | Same as user mode |
| `ii run <pkg>` | ✅ Runs from user paths | Same as user mode |
| `ii tar <action>` | ✅ `~/.local/opt/ii-tar/` | `/usr/local/opt/ii-tar/` |
| `ii app-config <action>` | ✅ `~/.config/ii/apps/` | `/etc/ii/apps/` |
| `ii ri <pkg>` | ❌ Requires `sudo` (fails at native refresh) | Refreshes + installs |
| `ii` (no command) | ❌ Requires `sudo` (fails at native refresh) | Refreshes and updates all |

---

## Package Types

`ii` manages three categories of packages with different permission models:

### 1. Native Packages (apt, pacman, dnf)

Packages are managed by the system's package manager. **Always require `sudo`** for install, remove, and update operations. `ii` wraps the native package manager commands directly.

### 2. Flatpak Packages

Packages are managed by **Flatpak's own package management system**. `ii` delegates to the `flatpak` command. Flatpak has its own concept of user vs system installations — this is Flatpak's permission model, not `ii`'s.

### 3. ii-Managed Packages (AppImage, Tarball, Git releases, Cross-distro)

Packages are **fully managed by `ii`** — download, extraction, symlink creation, desktop file generation, updates, and removal. No external package manager is involved. `ii` controls the entire lifecycle. This includes cross-distro packages installed from DEB/RPM/Tarball repositories — `ii` downloads and extracts them directly, without using `apt` or `dnf`. These work without `sudo` by default (User mode) and with `sudo` install to system directories (System mode).

---

## How `ii` Determines Permissions

`ii` uses **ConfigMode** to decide where to read and write files:

| Mode | Config Dir | Cache Dir | Data Dir |
|------|-----------|-----------|----------|
| **User** (default) | `~/.config/ii` | `~/.cache/ii` | `~/.local/share/ii` |
| **System** (with `sudo` / `--system`) | `/etc/ii` | `/var/cache/ii` | `/var/lib/ii` |

**Detection logic:**
- `--system` flag → System mode
- `--user` flag → User mode
- Running as root (`geteuid() == 0`) → System mode
- Otherwise → User mode

---

## Type Filters

Many commands accept type filters to target specific package types:

| Filter | Aliases | Target |
|--------|---------|--------|
| `sys:` | `nat:`, `distro:`, `system:`, `native:`, `apt:`, `dnf:`, `pac:`, `pacman:` | Native system packages |
| `deb:` | — | Cross-distro DEB packages |
| `rpm:` | — | Cross-distro RPM packages |
| `tar:` | `tarball:` | Cross-distro tarball packages |
| `zst:` | — | Cross-distro zst packages |
| `git:` | — | Git release packages (GitHub/GitLab) |
| `appimage:` | `appi:` | AppImage packages |
| `flatpak:` | `fp:` | Flatpak packages |

---

## Detailed Command Behavior

### `ii refresh` — Refresh Package Cache

Refreshes native package manager cache and/or cross-distro repository metadata. Type filters can be used to refresh only specific repository types (skipping native PM refresh).

**Type filters:**
- `ii refresh sys:` — Refreshes native package manager cache only (requires `sudo`)
- `ii refresh deb:` — Refreshes DEB repositories only (no `sudo` required)
- `ii refresh rpm:` — Refreshes RPM repositories only (no `sudo` required)
- `ii refresh tar:` — Refreshes tarball repositories only (no `sudo` required)
- `ii refresh zst:` — Refreshes zst repositories only (no `sudo` required)

| Scenario | Behavior |
|----------|----------|
| `ii refresh` | Refreshes native PM cache + all cross-distro repos. Native PM refresh fails without `sudo`. |
| `sudo ii refresh` | Refreshes both native PM cache and all cross-distro repos. |
| `ii refresh deb:` | Refreshes only DEB repositories. No `sudo` required. |
| `ii refresh tar:` | Refreshes only tarball repositories. No `sudo` required. |
| `ii refresh sys:` | Refreshes only native PM cache. Requires `sudo`. |
| `sudo ii refresh --user` | Forces user mode, cross-distro only. |

**Native PM commands executed:**
- Arch/Manjaro: `pacman -Syy`
- Debian/Ubuntu: `apt-get update`
- Fedora/RHEL: `dnf makecache`

**Best Practice:** Always run `sudo ii refresh` for full refresh. Use type filters for quick cross-distro-only refreshes.

---

### `ii update` — Update Packages

Updates packages based on their type. **Does not refresh repositories** — use `ii ru` for refresh + update, or run `ii refresh` separately first.

**Type filters:**
- `ii update sys:` — Updates native system packages only (requires `sudo`)
- `ii update git:` — Updates git release packages only (no `sudo` required)
- `ii update tar:` — Updates tarball packages only (no `sudo` required)
- `ii update zst:` — Updates zst packages only (no `sudo` required)
- `ii update appimage:` — Updates AppImage packages only (no `sudo` required)
- `ii update flatpak:` — Updates Flatpak packages only (no `sudo` required)
- `ii update deb:` — Updates DEB packages only (requires `sudo` — makepkg + `pacman -U`)
- `ii update rpm:` — Updates RPM packages only (requires `sudo` — makepkg + `pacman -U`)

#### Native Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ❌ Error: permission denied | Updates via native package manager |

#### Flatpak Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Updates Flatpak user installation | Updates Flatpak system installation |

#### Git Release Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Updates in user directories (`~/.local/bin/`) | Updates in system directories (`/usr/local/bin/`) |

#### AppImage Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Updates in user directories (`~/.local/share/ii/appimage/`) | Updates in system directories (`/opt/ii/appimage/`) |

#### Cross-distro DEB/RPM Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ❌ Requires `sudo` (makepkg + `pacman -U`) | Updates in system directories |

#### Cross-distro Tarball/Zst Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Updates in user directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) (direct extraction) | Updates in system directories |

#### Self-update (ii itself)

Works without `sudo` — downloads new binary and replaces in-place atomically.

---

### `ii ru` — Refresh and Update

Refreshes repositories then updates packages. With a type filter, refreshes only that type's repos and updates only that type. This is the recommended way to refresh and update in a single command.

**Type filters:**
- `ii ru sys:` — Refreshes native PM cache, then updates native packages (requires `sudo`)
- `ii ru deb:` — Refreshes DEB repos, then updates DEB packages (requires `sudo`)
- `ii ru rpm:` — Refreshes RPM repos, then updates RPM packages (requires `sudo`)
- `ii ru tar:` — Refreshes tar repos, then updates tar packages (no `sudo` required)
- `ii ru zst:` — Refreshes zst repos, then updates zst packages (no `sudo` required)
- `ii ru git:` — Updates git packages (no repo refresh needed, no `sudo` required)
- `ii ru appimage:` — Updates AppImage packages (no repo refresh needed, no `sudo` required)
- `ii ru flatpak:` — Updates Flatpak packages (no repo refresh needed, no `sudo` required)

| Scenario | Behavior |
|----------|----------|
| `ii ru` | Refreshes all repos + updates all packages. Fails without `sudo` at native refresh. |
| `sudo ii ru` | Refreshes all repos + updates all packages. |
| `ii ru deb:` | Refreshes DEB repos + updates DEB packages. Requires `sudo` for makepkg. |
| `ii ru tar:` | Refreshes tar repos + updates tar packages. No `sudo` required. |
| `ii ru git:` | Updates git packages only. No refresh needed, no `sudo` required. |

---

### `ii install` — Install Packages

#### Native Packages (apt/pacman/dnf)

Packages are managed by the system package manager. **Requires root access.**

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ❌ Error: requires root | Installs system-wide via native package manager |

#### Flatpak Packages

Packages are managed by **Flatpak's own package system**. `ii` delegates to the `flatpak` CLI. Flatpak has its own user/system installation concept — this is not `ii`'s permission model but Flatpak's.

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| `flatpak --user install` → installs to `~/.local/share/flatpak` | `flatpak --system install` → installs to `/var/lib/flatpak` |

> **Note:** This is Flatpak's own installation model. `ii` passes through to Flatpak which decides user vs system based on whether it is run as root.

#### Git Release Packages

**Fully managed by `ii`.** Downloads release assets from GitHub/GitLab. No `sudo` required in User mode.

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Installs to `~/.local/bin/` | Installs to `/usr/local/bin/` |

#### AppImage Packages

**Fully managed by `ii`.** Downloads AppImage files and creates symlinks. No `sudo` required in User mode.

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Installs to `~/.local/share/ii/appimage/` | Installs to `/opt/ii/appimage/` |

#### Cross-distro Packages (DEB/RPM/Tarball)

**Fully managed by `ii`.** Packages from DEB/RPM/Tarball repositories are downloaded and processed by `ii` directly — no external package manager is used.

| Package Type | User Mode (without `sudo`) | System Mode (with `sudo`) |
|-------------|---------------------------|-------------------------|
| **DEB** (`deb:<pkg>`) | ✅ Installs to user directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| **RPM** (`rpm:<pkg>`) | ✅ Installs to user directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | System directories |
| **Tarball** (`tar:<pkg>`) | ✅ Installs to `~/.local/bin/` + `~/.local/share/ii/apps/` | System directories |

> **Important:** While installation works without `sudo`, **updating DEB/RPM packages requires `sudo`** because the update process uses `makepkg` followed by `sudo pacman -U`. Tarball package updates do not require `sudo` (direct extraction).

**Best Practice:** Install without `sudo` for user-local tools. Use `sudo` only when you need system-wide access.

---

### `ii remove` / `ii purge` — Remove Packages

#### Native Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ❌ Error: permission denied | Removes via native package manager |

#### Flatpak Packages

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| Removes from Flatpak user installation | Removes from Flatpak system installation |

#### ii-Managed Packages (AppImage, Tarball, Git, Cross-distro)

| User Mode (without `sudo`) | System Mode (with `sudo`) |
|---------------------------|--------------------------|
| ✅ Removes from user directories (`~/.local/bin/` + `~/.local/share/ii/apps/`) | Removes from system directories (`/usr/local/bin/`) |

---

### `ii search` — Search Packages

Read-only operation. Works identically with or without `sudo`.

- Queries native PM: `apt-cache search`, `pacman -Ss`, etc.
- Queries Flatpak: `flatpak search`
- Queries cross-distro repositories

---

### `ii history` — Operation History

| Mode | Database |
|------|----------|
| User | `~/.local/share/ii/ii.db` |
| System | `/var/lib/ii/ii.db` |

---

### `ii cleanup` — Clean Cache

| Mode | Cache Directory |
|------|----------------|
| User | `~/.cache/ii` |
| System | `/var/cache/ii` |

---

### `ii repo` — Repository Management

All repo operations work without `sudo`. Running with `sudo` changes the config directory:

| Mode | Repo Config Dir | Keyrings Dir |
|------|----------------|--------------|
| User | `~/.config/ii/repos.d/` | `~/.config/ii/keyrings/` |
| System | `/etc/ii/repos.d/` | `/etc/ii/keyrings/` |

---

### `ii undo` / `ii redo` — Undo/Redo Operations

Permission requirements depend on the original operation being undone/redone:
- Native package operations require `sudo`
- All other operations work without `sudo`

---

### `ii tar` — Tarball Tool Management

**Fully managed by `ii`.** No external package manager is involved. `ii` controls slot management, symlinks, and version switching.

| Subcommand | User Mode (without `sudo`) | System Mode (with `sudo`) |
|------------|---------------------------|-------------------------|
| `tar install` | `~/.local/opt/ii-tar` + `~/.local/bin` | `/usr/local/opt/ii-tar` + `/usr/local/bin` |
| `tar list` | Reads user database | Reads system database |
| `tar run` | Runs from user slot | Runs from system slot |
| `tar default` | Sets user symlink | Sets system symlink |
| `tar cleanup` | Cleans user directory | Cleans system directory |

---

### `ii cross` — Cross-Distro Operations (Deprecated)

> **Deprecated:** Use type shortcuts instead (`ii deb:<pkg>`, `ii rpm:<pkg>`, `ii tar:<pkg>`).

Cross-distro packages are downloaded and processed by `ii` directly — no external package manager is used for installation. However, **DEB/RPM package updates require `sudo`** because they use `makepkg` followed by `sudo pacman -U`. Tarball package updates do not require `sudo`.

---

### `ii build` — Build from Source

| Scenario | Behavior |
|----------|----------|
| `ii build <path>` | Builds using `makepkg` — no root needed |
| `ii build <path> --install` | Builds then installs — may need root for native PM |

---

### `ii app-config` — App Configuration

All operations work without `sudo`. Config stored in:
- User: `~/.config/ii/apps/`
- System: `/etc/ii/apps/`

---

## Shortcuts

Empty type selectors expand to `ii ru <type:>` (refresh + update). This provides the common workflow of refreshing then updating in a single command.

| Shortcut | Expands To | Behavior |
|----------|-----------|----------|
| `ii deb:` | `ii ru deb:` | Refreshes DEB repos, then updates DEB packages |
| `ii rpm:` | `ii ru rpm:` | Refreshes RPM repos, then updates RPM packages |
| `ii tar:` | `ii ru tar:` | Refreshes tar repos, then updates tar packages |
| `ii zst:` | `ii ru zst:` | Refreshes zst repos, then updates zst packages |
| `ii git:` | `ii ru git:` | Updates git release packages |
| `ii appimage:` | `ii ru appimage:` | Updates AppImage packages |
| `ii flatpak:` | `ii ru flatpak:` | Updates Flatpak packages |
| `ii sys:` | `ii ru sys:` | Refreshes native PM cache, then updates native packages |
| `ii <package>` | `ii install <package>` | Installs the package |

> **Note:** To update without refreshing first, use `ii update <type:>` explicitly. For example, `ii update deb:` updates DEB packages without refreshing DEB repositories first.

---

## Common Workflows

### Full system refresh and update
```bash
sudo ii ru
```

### Install a native package (requires `sudo`)
```bash
sudo ii install vim
```

### Install a user-local tool — User mode (no `sudo` needed)
```bash
ii install git:https://github.com/sharkdp/bat
```

### Install an AppImage — User mode
```bash
ii install appimage:https://github.com/example/app.AppImage
```

### Install a tarball to system-wide location — System mode
```bash
sudo ii install tar:https://example.com/tool.tar.gz
```

### Install a Flatpak in User mode
```bash
ii install flatpak:org.gimp.GIMP
```

### Install a Flatpak in System mode
```bash
sudo ii install flatpak:org.gimp.GIMP
```

### Refresh and update only DEB packages (shortcut)
```bash
sudo ii deb:
```

### Refresh and update only tarball packages (shortcut, no `sudo`)
```bash
ii tar:
```

### Update only git releases — without refreshing (no `sudo`)
```bash
ii update git:
```

### Update only DEB packages — without refreshing (requires `sudo`)
```bash
sudo ii update deb:
```

### Refresh only DEB repositories — User mode (no `sudo`)
```bash
ii refresh deb:
```

### Refresh only tarball repositories — User mode (no `sudo`)
```bash
ii refresh tar:
```

### Refresh native package manager cache only
```bash
sudo ii refresh sys:
```

### Check what would be updated
```bash
ii update --dry-run
```

---

## Install Paths Summary

### User Mode (without `sudo`)

| Type | Binary Location | Data Location |
|------|----------------|---------------|
| AppImage | `~/.local/bin/` | `~/.local/share/ii/appimage/` |
| Tarball | `~/.local/bin/` | `~/.local/opt/ii-tar/` |
| Git release | `~/.local/bin/` | `~/.local/share/ii/apps/` |
| Cross-distro (deb:/rpm:/tar:) | `~/.local/bin/` | `~/.local/share/ii/apps/` |
| Flatpak | — | `~/.local/share/flatpak/` (Flatpak's own) |

### System Mode (with `sudo`)

| Type | Binary Location | Data Location |
|------|----------------|---------------|
| AppImage | `/opt/ii/appimage/` | `/opt/ii/appimage/` |
| Tarball | `/usr/local/bin/` | `/usr/local/opt/ii-tar/` |
| Git release | `/usr/local/bin/` | `/usr/local/share/ii/apps/` |
| Cross-distro (deb:/rpm:/tar:) | System directories | System directories |
| Flatpak | — | `/var/lib/flatpak/` (Flatpak's own) |
| Native | System PM manages | System PM manages |

---

## Troubleshooting

### Permission Denied Errors

If you encounter permission errors when running `ii` commands:

1. **Native package operations**: Always require `sudo`. Run with `sudo ii <command>` or use `sudo -i` for a root shell.
2. **DEB/RPM package updates**: Require `sudo` because the update process uses `makepkg` followed by `sudo pacman -U`. Use `sudo ii deb:` or `sudo ii rpm:`.
3. **Mixed installation modes**: If you installed packages in User mode but are trying to manage them with `sudo`, the paths will differ. Use `ii history` to check where packages are installed.
4. **System directory access**: If you need system-wide access to ii-managed packages, re-install with `sudo` or use symbolic links.

### Checking Installation Locations

To determine where a package is installed:

```bash
# Check database location (User or System mode)
ii history

# View package details
ii history | grep <package-name>
```

### Resolving Mode Conflicts

If you have packages installed in both User and System modes:

1. Decide which mode you prefer for consistency
2. Remove packages from the unwanted mode:
   ```bash
   # Remove from User mode
   ii remove <package>

   # Remove from System mode
   sudo ii remove <package>
   ```
3. Re-install in your preferred mode

### Flatpak User vs System Confusion

Flatpak maintains separate user and system installations. To check both:

```bash
# List user installations
flatpak list --user

# List system installations
sudo flatpak list --system
```
