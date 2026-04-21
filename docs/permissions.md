# Permissions Guide

This document describes how `ii` handles permissions for every command — commands requiring `sudo` privileges, those that work without elevated access, and how behavior differs between user and system modes.

## Quick Reference

| Command | User Mode | System Mode (with `sudo`) |
|---------|-----------|--------------------------|
| **Install** | | |
| `ii install <native>` / `ii i <native>` | ❌ Requires `sudo` | Installs via native package manager |
| `ii install flatpak:<pkg>` / `ii i flatpak:<pkg>` | ✅ Flatpak user installation | Flatpak system installation |
| `ii install git:<pkg>` / `ii i git:<pkg>` | ✅ User directories | System directories |
| `ii install tar:<pkg>` / `ii i tar:<pkg>` | ✅ User directories | System directories |
| `ii install appimage:<pkg>` / `ii i appimage:<pkg>` | ✅ User directories | System directories |
| `ii install <deb:\rpm:\tar:repo>` / `ii i <repo>` | ✅ User directories | System directories |
| `ii install cross:<pkg>` / `ii i cross:<pkg>` | ⚠️ May need `sudo` (uses makepkg) | System directories |
| **Remove** | | |
| `ii remove <native>` / `ii rm <native>` | ❌ Requires `sudo` | Removes via native package manager |
| `ii remove flatpak:<pkg>` / `ii rm flatpak:<pkg>` | ✅ Removes from user Flatpak | Removes from system Flatpak |
| `ii remove <git:\tar:\appimage:\cross:> / `ii rm <type>` | ✅ Removes from user directories | Removes from system directories |
| **Update** | | |
| `ii update` / `ii u` | ⚠️ Partial (native requires `sudo`) | Updates all packages |
| `ii update git:` / `ii u git:` | ✅ Updates git releases | System directories |
| `ii update tar:` / `ii u tar:` | ✅ Updates tarball packages | System directories |
| `ii update appimage:` / `ii u appimage:` | ✅ Updates AppImage packages | System directories |
| `ii update cross:` / `ii u cross:` | ⚠️ May need `sudo` (uses makepkg) | System directories |
| **Refresh** | | |
| `ii refresh` / `ii r` | ⚠️ Partial (native requires `sudo`) | Refreshes all repositories |
| `ii refresh git:` / `ii r git:` | ✅ Refreshes git repositories | Same as user mode |
| `ii refresh tar:` / `ii r tar:` | ✅ Refreshes tarball repositories | Same as user mode |
| `ii refresh appimage:` / `ii r appimage:` | ✅ Refreshes AppImage repositories | Same as user mode |
| `ii refresh cross:` / `ii r cross:` | ⚠️ May need `sudo` (uses makepkg) | Same as user mode |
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
| `ii ri <pkg>` | ⚠️ Partial (native requires `sudo`) | Refreshes + installs all |
| `ii` (no command) | ⚠️ Partial (native fails) | Refreshes and updates all |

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

| Mode                                  | Config Dir     | Cache Dir       | Data Dir            |
| ------------------------------------- | -------------- | --------------- | ------------------- |
| **User** (default)                    | `~/.config/ii` | `~/.cache/ii`   | `~/.local/share/ii` |
| **System** (with `sudo` / `--system`) | `/etc/ii`      | `/var/cache/ii` | `/var/lib/ii`       |

**Detection logic:**
- `--system` flag → System mode
- `--user` flag → User mode
- Running as root (`geteuid() == 0`) → System mode
- Otherwise → User mode

---

## Detailed Command Behavior

### `ii refresh` — Refresh Package Cache

Refreshes both native package manager cache and cross-distro repository metadata. Version filters can be used to refresh specific package types.

**Version filters:**
- `ii refresh git:` — Refreshes git release repositories only
- `ii refresh tar:` — Refreshes tarball repositories only
- `ii refresh appimage:` — Refreshes AppImage repositories only
- `ii refresh cross:` — Refreshes cross-distro repositories (may need `sudo` for makepkg operations)

| Scenario                 | Behavior                                                                          |
| ------------------------ | --------------------------------------------------------------------------------- |
| `ii refresh` (no sudo)   | Refreshes cross-distro repos only. Native PM refresh fails with permission error. |
| `sudo ii refresh`        | Refreshes both native PM cache and cross-distro repos.                            |
| `sudo ii refresh --user` | Forces user mode, cross-distro only.                                              |

**Native PM commands executed:**
- Arch/Manjaro: `pacman -Syy`
- Debian/Ubuntu: `apt-get update`
- Fedora/RHEL: `dnf makecache`

**Best Practice:** Always run `sudo ii refresh` for full refresh.

---

### `ii install` — Install Packages

#### Native Packages (apt/pacman/dnf)

Packages are managed by the system package manager. **Requires root access.**

| User Mode (without `sudo`) | System Mode (with `sudo`)                       |
| -------------------------- | ----------------------------------------------- |
| ❌ Error: requires root     | Installs system-wide via native package manager |

#### Flatpak Packages

Packages are managed by **Flatpak's own package system**. `ii` delegates to the `flatpak` CLI. Flatpak has its own user/system installation concept — this is not `ii`'s permission model but Flatpak's.

| User Mode (without `sudo`)                                      | System Mode (with `sudo`)                                   |
| --------------------------------------------------------------- | ----------------------------------------------------------- |
| `flatpak --user install` → installs to `~/.local/share/flatpak` | `flatpak --system install` → installs to `/var/lib/flatpak` |

> **Note:** This is Flatpak's own installation model. `ii` passes through to Flatpak which decides user vs system based on whether it's run as root.

#### ii-Managed Packages (AppImage, Tarball, Git releases, Cross-distro)

**Fully managed by `ii`.** No external package manager is involved. `ii` handles: download, extraction, binary symlink, desktop file creation, and all updates/removal. This includes cross-distro packages from DEB/RPM/Tarball repositories — `ii` downloads and extracts them directly without using `apt` or `dnf`. Running with `sudo` changes where files are placed.

> **Note:** Cross-distro packages (installed with `cross:`) may require `sudo` for certain operations that use `makepkg`, even in User mode. AppImage, Tarball, and Git release packages do not require `sudo` in User mode.

| Package Type                      | User Mode (without `sudo`)                  | System Mode (with `sudo`) |
| --------------------------------- | ------------------------------------------- | ------------------------- |
| **AppImage**                      | `~/.local/share/ii/appimage/`               | `/opt/ii/appimage/`       |
| **Tarball**                       | `~/.local/bin/`                             | `/usr/local/bin/`         |
| **Git release**                   | `~/.local/bin/`                             | `/usr/local/bin/`         |
| **Cross-distro** (deb:/rpm:/tar:) | `~/.local/bin/` + `~/.local/share/ii/apps/` | System directories        |

**Best Practice:** Install without `sudo` for user-local tools. Use `sudo` only when you need system-wide access.

---

### `ii remove` / `ii purge` — Remove Packages

#### Native Packages

| User Mode (without `sudo`) | System Mode (with `sudo`)          |
| -------------------------- | ---------------------------------- |
| ❌ Error: permission denied | Removes via native package manager |

#### Flatpak Packages

| User Mode (without `sudo`)             | System Mode (with `sudo`)                |
| -------------------------------------- | ---------------------------------------- |
| Removes from Flatpak user installation | Removes from Flatpak system installation |

#### ii-Managed Packages (AppImage, Tarball, Git, Cross-distro)

| User Mode (without `sudo`)    | System Mode (with `sudo`)       |
| ----------------------------- | ------------------------------- |
| Removes from user directories | Removes from system directories |

---

### `ii update` — Update Packages

Updates packages based on their type. Version filters can be used to update specific package types.

**Version filters:**
- `ii update git:` — Updates git release packages only (no `sudo` required)
- `ii update tar:` — Updates tarball packages only (no `sudo` required)
- `ii update appimage:` — Updates AppImage packages only (no `sudo` required)
- `ii update cross:` — Updates cross-distro packages only (may need `sudo` for makepkg operations)

#### Native Packages

| User Mode (without `sudo`) | System Mode (with `sudo`)          |
| -------------------------- | ---------------------------------- |
| ❌ Error: permission denied | Updates via native package manager |

#### Flatpak Packages

| User Mode (without `sudo`)        | System Mode (with `sudo`)           |
| --------------------------------- | ----------------------------------- |
| Updates Flatpak user installation | Updates Flatpak system installation |

#### ii-Managed Packages (AppImage, Tarball, Git, Cross-distro)

| User Mode (without `sudo`)  | System Mode (with `sudo`)     |
| --------------------------- | ----------------------------- |
| Updates in user directories | Updates in system directories |

#### Self-update (ii itself)

Works without `sudo` — downloads new binary and replaces in-place atomically.

---

### `ii search` — Search Packages

Read-only operation. Works identically with or without `sudo`.

- Queries native PM: `apt-cache search`, `pacman -Ss`, etc.
- Queries Flatpak: `flatpak search`
- Queries cross-distro repositories

---

### `ii history` — Operation History

| Mode   | Database                  |
| ------ | ------------------------- |
| User   | `~/.local/share/ii/ii.db` |
| System | `/var/lib/ii/ii.db`       |

---

### `ii cleanup` — Clean Cache

| Mode   | Cache Directory |
| ------ | --------------- |
| User   | `~/.cache/ii`   |
| System | `/var/cache/ii` |

---

### `ii repo` — Repository Management

All repo operations work without `sudo`. Running with `sudo` changes the config directory:

| Mode   | Repo Config Dir         | Keyrings Dir             |
| ------ | ----------------------- | ------------------------ |
| User   | `~/.config/ii/repos.d/` | `~/.config/ii/keyrings/` |
| System | `/etc/ii/repos.d/`      | `/etc/ii/keyrings/`      |

---

### `ii undo` / `ii redo` — Undo/Redo Operations

Permission requirements depend on the original operation being undone/redone:
- Native package operations require `sudo`
- All other operations work without `sudo`

---

### `ii tar` — Tarball Tool Management

**Fully managed by `ii`.** No external package manager is involved. `ii` controls slot management, symlinks, and version switching.

| Subcommand    | User Mode (without `sudo`)             | System Mode (with `sudo`)                  |
| ------------- | -------------------------------------- | ------------------------------------------ |
| `tar install` | `~/.local/opt/ii-tar` + `~/.local/bin` | `/usr/local/opt/ii-tar` + `/usr/local/bin` |
| `tar list`    | Reads user database                    | Reads system database                      |
| `tar run`     | Runs from user slot                    | Runs from system slot                      |
| `tar default` | Sets user symlink                      | Sets system symlink                        |
| `tar cleanup` | Cleans user directory                  | Cleans system directory                    |

---

### `ii cross` — Cross-Distro Operations

**Fully managed by `ii`.** Cross-distro packages (deb:/rpm:/tar:) are downloaded and extracted by `ii` itself — no external package manager is used. Most operations work without `sudo`, but some operations that use `makepkg` may require `sudo`:
- Packages installed to `~/.local/bin/` and `~/.local/share/ii/apps/`
- Repository metadata cached in `~/.cache/ii`
- May require `sudo` for `makepkg` operations during build or install

---

### `ii build` — Build from Source

| Scenario                    | Behavior                                           |
| --------------------------- | -------------------------------------------------- |
| `ii build <path>`           | Builds using `makepkg` — no root needed            |
| `ii build <path> --install` | Builds then installs — may need root for native PM |

---

### `ii app-config` — App Configuration

All operations work without `sudo`. Config stored in:
- User: `~/.config/ii/apps/`
- System: `/etc/ii/apps/`

---

## Common Workflows

### Full system refresh and update
```bash
sudo ii refresh && sudo ii update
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

### Check what would be updated
```bash
ii update --dry-run
```

### Update only git releases — User mode
```bash
ii update git:
```

### Update only cross-distro packages (may need `sudo`)
```bash
sudo ii update cross:
```

### Refresh only AppImage repositories — User mode
```bash
ii refresh appimage:
```

### Refresh all repositories — System mode
```bash
sudo ii refresh
```

---

## Install Paths Summary

### User Mode (without `sudo`)

| Type                          | Binary Location | Data Location                             |
| ----------------------------- | --------------- | ----------------------------------------- |
| AppImage                      | `~/.local/bin/` | `~/.local/share/ii/appimage/`             |
| Tarball                       | `~/.local/bin/` | `~/.local/opt/ii-tar/`                    |
| Git release                   | `~/.local/bin/` | `~/.local/share/ii/apps/`                 |
| Cross-distro (deb:/rpm:/tar:) | `~/.local/bin/` | `~/.local/share/ii/apps/`                 |
| Flatpak                       | —               | `~/.local/share/flatpak/` (Flatpak's own) |

### System Mode (with `sudo`)

| Type                          | Binary Location     | Data Location                       |
| ----------------------------- | ------------------- | ----------------------------------- |
| AppImage                      | `/opt/ii/appimage/` | `/opt/ii/appimage/`                 |
| Tarball                       | `/usr/local/bin/`   | `/usr/local/opt/ii-tar/`            |
| Git release                   | `/usr/local/bin/`   | `/usr/local/share/ii/apps/`         |
| Cross-distro (deb:/rpm:/tar:) | System directories  | System directories                  |
| Flatpak                       | —                   | `/var/lib/flatpak/` (Flatpak's own) |
| Native                        | System PM manages   | System PM manages                   |

---

## Troubleshooting

### Permission Denied Errors

If you encounter permission errors when running `ii` commands:

1. **Native package operations**: Always require `sudo`. Run with `sudo ii <command>` or use `sudo -i` for a root shell.
2. **Mixed installation modes**: If you installed packages in User mode but are trying to manage them with `sudo`, the paths will differ. Use `ii history` to check where packages are installed.
3. **System directory access**: If you need system-wide access to ii-managed packages, re-install with `sudo` or use symbolic links.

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
