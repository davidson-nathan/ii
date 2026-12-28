# Permissions

ii uses user and system installation modes. By default, a root process uses
system mode and other processes use user mode. Use `--user` or `--system` to
select a mode explicitly. System operations require root privileges.

## Installations

| Source | User mode | System mode |
| --- | --- | --- |
| Native packages | Unavailable | Root required |
| DEB, RPM, ZST | Installation requires root | Root required |
| Flatpak | User installation | System installation |
| Git, URL, AppImage, tarball | User directories | System directories |
| Language runtimes | User slots | System slots where supported |

For example, use `sudo ii install htop` for a native package. For an
ii-managed application, run `ii` without sudo to install for the current
user. Ensure `~/.local/bin` is on your `PATH`.

## Updates and refresh

| Task | Command | Privileges |
| --- | --- | --- |
| Update native packages | `ii update sys:` | Requests sudo when needed |
| Check native updates | `ii outdated sys:` | User, uses last refreshed metadata |
| Refresh native metadata | `ii refresh sys:` | Requests sudo when needed |
| Refresh ii repositories | `ii refresh` | User or root, ii-managed repositories only |
| Update a managed source | `ii update git:` | Depends on installation mode |
| Update all sources | `ii update all:` | Requests sudo for native package-manager commands when needed |

Run `ii update all:` as your normal user to include user-local installations.
For root-owned standalone ii installations, a normal `ii update` checks for a
new release without requesting sudo. If one is available, it suggests
`sudo ii update ii`. Run that command to update the system installation.
Running the entire command with sudo selects system-mode configuration by default.
System-owned ii installations can still require root.

Refreshing metadata changes the local cache. Use `ii outdated all: --refresh`
to check after refreshing. Review the selected scope before running commands
with sudo, since root uses system-mode configuration by default.

## Paths

| Role | User mode | System mode |
| --- | --- | --- |
| Config | `~/.config/ii/` | `/etc/ii/` |
| Cache | `~/.cache/ii/` | `/var/cache/ii/` |
| Data | `~/.local/share/ii/` | `/var/lib/ii/` |
| Git, URL and tarball apps | `~/.local/share/ii/apps/` | `/opt/ii/apps/` |
| AppImages | `~/.local/share/ii/appimage/` | `/opt/ii/appimage/` |
| Launchers | `~/.local/bin/` | `/usr/local/bin/` |
| Flatpak | `~/.local/share/flatpak/` | `/var/lib/flatpak/` |

User config, cache and data paths follow XDG settings when configured. Native
and cross-format packages use locations selected by the native package manager.

## Recovery and troubleshooting

- If a native transaction needs root, rerun it with sudo after reviewing the
  command.
- DEB and RPM conversion on Arch requires root for installation and the
  appropriate build tools.
- For mixed user and system installations, inspect history in the matching
  mode. Use `ii undo` or `ii redo` in the same context as the original operation.
- Repository commands use the configuration directory for the selected mode.

See [Cross-distribution installation](../guides/cross-install.md) and
[Configuration](configuration.md).

[Documentation index](../README.md)
