# Command Reference

CLI reference for ii. See also [configuration](configuration.md) and [permissions](permissions.md).

## Quick reference

| Task | Command |
| --- | --- |
| Install native package | `ii htop` |
| Install GitHub release | `ii git:https://github.com/sharkdp/bat` |
| Install Flatpak | `ii fpk:com.spotify.Client` |
| Install AppImage | `ii app:https://example.com/App.AppImage` |
| Install from URL | `ii url:https://example.com/app.tar.gz` |
| Install cross-distro | `sudo ii deb:firefox` |
| Remove | `ii remove <package>` |
| Remove all slots | `ii remove <package> --all-slots` |
| Update all | `ii` or `ii update` |
| Update by type | `ii update git:` |
| Search | `ii search <query>` |
| List | `ii list` |
| History | `ii history` |
| Undo / redo | `ii undo` / `ii redo` |
| Refresh + update | `ii ru` |
| Add repo | `ii repo add deb <name> <url> --dist <dist> --component <main>` |
| Uninstall ii | `ii self-uninstall` |
| Get help | `ii --help` |

## Contents

- [Global options](#global-options)
- [Output style](#output-style)
- [install, remove, update, refresh](#install-remove-update)
- [Source-type prefixes](#source-type-prefixes)
- [Repositories](#repositories)
- [Tarball tools (`ii tar`)](#tarball-tools-ii-tar)
- [App configuration](#app-configuration)
- [History](#history)
- [Build](#build)
- [Utility](#utility)
- [Self-uninstall](#self-uninstall)
- [Environment variables](#environment-variables)
- [Exit codes](#exit-codes)
- [Completions and configuration checks](#completions-and-configuration-checks)

## Global options

| Option | Description |
| --- | --- |
| `-a`, `--animation <ANIMATION>` | Loading animation: dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random |
| `--demo` | Run loading animation demo |
| `-p`, `--process <TYPE>` | Demo process type: fetch, install, compute (default: fetch) |
| `-n`, `--name <NAME>` | Demo greeting name |
| `-v`, `--verbose` | Verbose output |
| `--debug` | Debug diagnostics logging |
| `--debug-log <PATH>` | Custom debug log path (implies `--debug`) |
| `--dry-run` | Show actions without executing |
| `--system` | System-wide mode (root/sudo). Native packages always need this. |
| `--user` | User-local mode. Not valid for native or DEB/RPM/ZST. OK for Flatpak, AppImage, tarball, build, git, URL. |
| `-y`, `--yes` | Auto-answer yes to prompts |
| `--no-confirm` | Skip all prompts (scripts) |
| `--cache-dir <PATH>` | Override cache directory |
| `--no-auto-cleanup` | Disable startup auto-cleanup |
| `--cache-threshold <SIZE>` | Startup cleanup threshold (for example `500MB`, `2GB`) |
| `--theme <THEME>` | default, dark, light, monochrome |
| `--output-style <STYLE>` | Output style for this run: polished or compact |
| `--concurrent <N>` | Max concurrent downloads (1-16, default 4) |
| `--no-parallel` | Same as `--concurrent 1` |
| `--slot <SLOT>` | Install to a named slot |
| `-h`, `--help` | Help |
| `-V`, `--version` | Version |

---

## Output style

The saved default is configured with `[output] style = "polished"` or
`[output] style = "compact"` in `ii.conf`. `polished` is the default, and
`default` remains a compatible config alias for it. The CLI override affects
only the current invocation and takes precedence over the config file.

This command prints the installed ii version to stdout using compact output:

```bash
ii --output-style compact version
```

---

## Install, remove, update

### install

Install one or more packages. The `install` keyword is optional.

```bash
ii install <package> [package...] [options]
ii <package> [package...] [options]
```

| Option | Description |
| --- | --- |
| `--format <FORMAT>` | Preferred git asset format: tar.gz, tar.xz, tar.bz2, tar.zst, zip, rpm, deb, appimage |
| `--asset <NUMBER\|NAME>` | Git asset by 1-based index or exact file name |
| `--prerelease` | Allow pre-release git versions |
| `--version <VERSION>` | Git release tag/version |
| `--arch <ARCH>` | Override arch for git asset match: x86_64, aarch64, armv7l, armhf, i686 |
| `--libc <LIBC>` | Override libc: gnu or musl |
| `--component <NAME>` | One binary from multi-binary packages |
| `--link-all` | Link all binaries (toolchains) |
| `--desktop` | Create a `.desktop` launcher entry |
| `--cli` | Skip `.desktop` creation |
| `--name <NAME>` | Override name for `url:` installs |

```bash
ii htop
ii htop git curl
ii ./package.deb
ii https://example.com/downloads/package.deb

ii deb:vscode
ii tar:vscode
ii rpm:vscode
ii zst:package-name

ii git:https://github.com/sharkdp/bat --format tar.gz
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/nathansandev/tulipscript --component garden
ii git:https://github.com/nathansandev/tulipscript --link-all

ii url:https://example.com/app-1.0.0-x86_64-linux.tar.gz
ii url:https://example.com/tool-v2.AppImage --name mytool

ii tar:vscode --desktop
ii git:https://github.com/sharkdp/bat --cli
ii firefox --slot nightly
```

### remove

```bash
ii remove <package> [package...] [options]
```

| Option | Description |
| --- | --- |
| `--all-slots` | Remove every slot for the package |

```bash
ii remove htop
ii remove firefox --all-slots
ii remove lazygit@v0.60
```

### purge

Remove package and its configuration files. Use with caution.

```bash
ii purge <package> [package...]
```

### update

```bash
ii update [package...]
```

```bash
ii                    # Refresh metadata, then update all supported types
ii update             # Update all without a separate refresh step
ii update ii          # One package
ii update git:        # All installed packages of a source type
ii update deb:
ii update rpm:
ii update zst:
ii update tar:
ii update app:
ii update fpk:
ii update sys:
```

Bare type prefixes (no package name) expand to refresh+update for that type:

```bash
ii git:
ii deb:
ii app:
ii fpk:
ii sys:
```

Canonical type selectors: `sys`, `git`, `deb`, `rpm`, `tar`, `zst`, `app`, `fpk`.

### refresh

```bash
ii refresh [type_filter]
```

```bash
ii refresh
ii refresh deb:
ii refresh tar:
ii refresh sys:
```

### ri / ru

```bash
ii ri <package> [package...]    # refresh then install
ii ru [type_filter]             # refresh then update (optional type filter)
```

```bash
ii ru
ii ru deb:
ii ru tar:
ii ru git:                      # update git packages (no repo refresh needed)
```

---

## Source-type prefixes

| Prefix | Install | Bulk update |
| --- | --- | --- |
| Native | `ii htop` | `ii sys:` |
| Git | `ii git:https://github.com/sharkdp/bat` | `ii git:` |
| URL | `ii url:https://example.com/app.tar.gz` | (reinstall with new URL) |
| Tarball | `ii tar:vscode` | `ii tar:` |
| DEB | `ii deb:firefox` | `ii deb:` |
| RPM | `ii rpm:google-chrome-stable` | `ii rpm:` |
| ZST | `ii zst:package-name` | `ii zst:` |
| AppImage | `ii app:https://example.com/App.AppImage` | `ii app:` |
| Flatpak | `ii fpk:com.spotify.Client` | `ii fpk:` |

```bash
ii deb:firefox
ii git:
ii
```

---

## Repositories

### repo add

```bash
ii repo add <type> <name> <url> [options]
```

| Option | Description |
| --- | --- |
| `-d`, `--dist <DIST>` | DEB distribution |
| `-c`, `--component <COMPONENT>` | DEB component |
| `--key-url <URL>` | GPG key URL (DEB/RPM) |
| `--no-key` | Skip GPG key verification (dangerous) |
| `-a`, `--archive-type <TYPE>` | Tarball archive type |
| `-i`, `--install-path <PATH>` | Tarball install path |

```bash
ii repo add deb vscode https://packages.microsoft.com/repos/vscode --dist stable --component main
ii repo add deb my-repo https://deb.example.com --dist jammy --component main --key-url https://example.com/key.asc

ii repo add rpm fedora https://download.fedoraproject.org/pub/fedora/linux/releases
ii repo add rpm fedora https://download.fedoraproject.org/pub/fedora/linux/releases --key-url https://example.com/key.asc

ii repo add tarball my-apps https://example.com/tarballs --archive-type tar.gz --install-path /opt/my-apps
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

Quote URLs that contain `&`, `?`, or spaces.

### repo list / remove / search / sync / status

```bash
ii repo list
ii repo remove <name>
ii repo search <package>
ii repo sync              # Align database with config (add/update/remove)
ii repo status            # Drift report only
```

---

## Tarball tools (`ii tar`)

Language runtimes and similar tools with slot-aware versions.

### tar install

```bash
ii tar install <package> [options]
```

| Option | Description |
| --- | --- |
| `--version <VERSION>` | Version (required) |
| `--slot <SLOT>` | Slot name (default: major.minor) |
| `--url <URL>` | Override download URL |
| `--checksum <SHA256>` | Explicit checksum |
| `--checksum-url <URL>` | Checksum file URL |
| `--no-default` | Do not set this slot as default |

```bash
ii tar install go --version 1.21.5
ii tar install nodejs --version 20.10.0 --slot lts
ii tar install rust --version 1.75.0 --slot stable --no-default
```

### tar list / run / default / cleanup

```bash
ii tar list [package]
ii tar run <package> [args...]
ii tar run node@20 --version
ii tar default <package> <slot>
ii tar cleanup [package] [--slot <SLOT>]
```

---

## App configuration

```bash
ii app-config list
ii app-config show <package>
ii app-config set <package> [options]
ii app-config edit <package>
ii app-config delete <package>
```

| Option | Description |
| --- | --- |
| `--custom-name <NAME>` | Display name |
| `--custom-desktop <PATH>` | Custom desktop file |
| `--post-hook <PATH>` | Post-install hook script |

```bash
ii app-config set vscode --custom-name "Visual Studio Code" --post-hook ~/.config/ii/hooks/vscode-post.sh
ii tar:vscode
```

Supports tarball, DEB, RPM, and URL customization flows. Hooks run on install and update.

---

## History

```bash
ii history [options]
ii history show <id>
ii undo [id]
ii redo [id]
```

| Option | Description |
| --- | --- |
| `-l`, `--limit <N>` | Max entries |
| `--package <PACKAGE>` | Filter by package |
| `--operation <TYPE>` | install, remove, update, purge, ... |
| `--source <TYPE>` | native, git-github, appimage, url, ... |
| `--status <STATE>` | `ok`, `failed`, or `undone` |
| `--plain` | Stable wide table with no ANSI colors or footer hints |
| `--json` | Stable JSON array only on stdout. Cannot be combined with `--plain`. |

```bash
ii history
ii history --limit 50
ii history --package bat --operation install
ii history --status failed
ii history --plain
ii history --json
ii history show 5
ii undo
ii undo 5
ii redo
```

`--status ok` selects successful transactions that have not been undone.
`--status failed` selects unsuccessful transactions. `--status undone` selects
transactions that were undone. Status filtering happens before `--limit`.

The normal list adapts its columns to terminal width and gives exact detail,
undo, and redo suggestions only for displayed transaction IDs. `--json` emits
an array with `id`, RFC3339 `timestamp`, `action`, `source`, `package`, `slot`,
`version`, `success`, `undone`, and `command` fields. JSON never includes
headers, hints, colors, or other human presentation text.

Undo/redo apply to successful install and remove transactions. Updates are
history-only (not reversible via undo).

---

## Build

```bash
ii build <path-to-PKGBUILD> [--install]
```

---

## Utility

### search / list

```bash
ii search <package>
ii list [type_filter] [options]
```

| Option | Description |
| --- | --- |
| `<type_filter>` | `git:`, `tar:`, `deb:`, `rpm:`, `zst:`, `app:`, `fpk:`, `sys:`, ... |
| `--name <NAME>` | Case-insensitive substring |
| `--updates` | Only packages with updates |
| `--slots` | Show slot information |

```bash
ii list
ii list git:
ii list sys:
ii list --updates
ii list --slots
ii list git: --name firefox --updates
```

### run

```bash
ii run <package> [options]
```

| Option | Description |
| --- | --- |
| `--slot <SLOT>` | Slot (or use `package@slot`) |
| `-b`, `--background` | Do not wait for exit |

```bash
ii run firefox
ii run firefox@nightly
ii run firefox --slot nightly
ii run firefox --background
```

### cleanup

```bash
ii cleanup [options]
```

| Option | Description |
| --- | --- |
| `--all` | All cache entries |
| `--expired` | Expired only |
| `--downloads` | Download cache |
| `--git` | Git metadata cache |
| `--repo` | Repo metadata cache |

```bash
ii cleanup --all
ii cleanup --expired --downloads
```

### version

```bash
ii version
```

### self-uninstall

```bash
ii self-uninstall [options]
```

Removes the ii binary, man page, and shell completions. Detects distro-package-manager ownership and refuses to proceed if ii was installed via apt/dnf/pacman.

| Option | Description |
| --- | --- |
| `-y`, `--yes` | Skip confirmation prompt |
| `--purge` | Also remove config, data, cache, and log directories |

```bash
ii self-uninstall                    # Remove artifacts (interactive)
ii self-uninstall -y                 # Remove artifacts (non-interactive)
ii self-uninstall --purge            # Remove artifacts + all data/config dirs
ii self-uninstall --yes --purge      # Full clean, no prompts
```

---

## Environment variables

Full list and cache TTLs: [configuration](configuration.md#environment-variables).

| Variable | Role | Default |
| --- | --- | --- |
| `RUST_LOG` | Log level | `info` |
| `II_CONFIG_DIR` | Config directory | `~/.config/ii/` |
| `II_THEME` | Theme | `default` |
| `II_CACHE_DIR` | Cache directory | `~/.cache/ii/` |
| `II_ALLOW_HTTP` | Allow plain HTTP downloads | unset (HTTPS only) |
| `II_INSTALL_SHA256` | Expected hash for `install.sh` | unset |
| `NO_COLOR` | Disable color | unset |

```bash
RUST_LOG=debug ii vim
II_THEME=dark ii vim
II_CACHE_DIR=/tmp/ii-cache ii vim
```

---

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | General error |
| 2 | Invalid usage |
| 3 | Package not found |
| 4 | Build failed |
| 5 | Download failed |
| 6 | Verification failed |

---

| Next |
| ---: |
| [Configuration](configuration.md) |

## Completions and configuration checks

`ii completions bash`, `ii completions zsh`, `ii completions fish`, and `ii completions tlsh` write the corresponding bundled static script to stdout. `make install` installs only the Bash, Zsh, and Fish assets in configurable conventional shell completion directories.

tlsh completions are workspace-scoped. `ii completions tlsh --workspace <WORKSPACE>` verifies that `workspace.tlsh.tlps` exists, creates the workspace's `completions/` directory when needed, and installs `completions/ii.tlps`. An identical existing file is left unchanged. A different existing file is preserved unless `--force` is supplied. Symlinked workspace components, the `completions/` directory, and the destination file are rejected.

The command does not edit the workspace manifest. The `ii` alias in `workspace.tlsh.tlps` must contain:

```tlp
completion: "completions/ii.tlps"
```

`ii config check` reads `ii.conf` and `config.toml` for the selected mode without initializing application state or creating ii directories, logs, or databases. It prints warnings for unknown keys, reports all errors, exits zero when there are no errors, and exits non-zero otherwise.

Last reviewed: 2026-07-20
