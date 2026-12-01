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
| Update native system | `sudo ii update` |
| Update every source | `sudo ii update --all` |
| Check for updates | `ii update --refresh --check` |
| Update by type | `ii update git:` or `ii git:` |
| Search | `ii search <query>` |
| List | `ii list` |
| Package detail | `ii info <package>` |
| System overview | `ii status` |
| Clear stale PM locks | `sudo ii fix locks` |
| History | `ii history` |
| Undo / redo | `ii undo` / `ii redo` |
| Add repo | `ii repo add deb <name> <url> --dist <dist> --component <main>` |
| Runtime tools | `ii tool install go --version 1.21.5` |
| Customization | `ii customize set <package> --custom-name "..."` |
| Configuration | `ii config show` |
| Uninstall ii | `ii self-uninstall` |
| Get help | `ii` or `ii --help` |

Bare `ii` prints help and exits successfully. It does not refresh, update, write history, or invoke a backend.

## Contents

- [Global options](#global-options)
- [Output style](#output-style)
- [install, remove, purge, update, refresh, run](#install-remove-purge-update-refresh-run)
- [Source-type prefixes](#source-type-prefixes)
- [Query commands](#query-commands)
- [Repositories](#repositories)
- [Tools (`ii tool`)](#tools-ii-tool)
- [Customize](#customize)
- [Configuration (`ii config`)](#configuration-ii-config)
- [History](#history)
- [Fix (recovery)](#fix-recovery)
- [Build and utility](#build-and-utility)
- [Self-uninstall](#self-uninstall)
- [Environment variables](#environment-variables)
- [Exit codes](#exit-codes)
- [Completions](#completions)

## Global options

| Option | Description |
| --- | --- |
| `-v`, `--verbose` | Verbose output |
| `-q`, `--quiet` | Suppress normal stdout; errors still go to stderr |
| `--debug` | Debug diagnostics logging |
| `--debug-log <PATH>` | Custom debug log path (implies `--debug`) |
| `--dry-run` | Show actions without executing |
| `--system` | System-wide mode (root/sudo). Conflicts with `--user`. |
| `--user` | User-local mode. Conflicts with `--system`. |
| `-y`, `--yes` | Auto-answer yes to prompts |
| `--non-interactive` | Fail when a prompt would be required (scripts) |
| `--cache-dir <PATH>` | One-invocation cache directory override |
| `--no-auto-cleanup` | Disable startup auto-cleanup |
| `--cache-threshold <SIZE>` | Startup cleanup threshold (for example `500MB`, `2GB`) |
| `--theme <THEME>` | default, dark, light, monochrome |
| `--output-style <STYLE>` | polished or compact |
| `--no-progress` | Disable progress indicators |
| `--no-color` | Disable ANSI colors |
| `--concurrent <N>` | Max concurrent downloads (1-16, default 4) |
| `-h`, `--help` | Help |
| `-V`, `--version` | Version |

Presentation flags never change transaction semantics. Warnings and errors write to stderr. Data and successful query results write to stdout.

## Output style

The saved default is configured with `[output] style = "polished"` or
`[output] style = "compact"` in `ii.conf`. The CLI override affects only the
current invocation.

```bash
ii --output-style compact list
ii -V
```

## Install, remove, purge, update, refresh, run

### install

Install one or more packages. The `install` keyword is optional for bare packages.

```bash
ii install <package> [package...] [options]
ii <package> [package...] [options]
```

| Option | Description |
| --- | --- |
| `--refresh` | Refresh relevant metadata before install |
| `--slot <SLOT>` | Install to a named slot |
| `--format <FORMAT>` | Preferred git asset format |
| `--asset <NUMBER\|NAME>` | Git asset by 1-based index or exact file name |
| `--prerelease` | Allow pre-release git versions |
| `--version <VERSION>` | Git release tag/version |
| `--arch <ARCH>` | Override arch for git asset match |
| `--libc <LIBC>` | Override libc: gnu or musl |
| `--component <NAME>` | One binary from multi-binary packages |
| `--link-all` | Link all binaries (toolchains) |
| `--desktop` | Create a `.desktop` launcher entry |
| `--cli` | Skip `.desktop` creation |
| `--name <NAME>` | Override name for `url:` installs |

```bash
ii htop
ii install --refresh curl
ii git:https://github.com/sharkdp/bat --format tar.gz
ii firefox --slot nightly
```

### remove / purge

```bash
ii remove <package> [package...] [--all-slots]
ii purge <package> [package...] [--all-slots]
```

### update

```bash
ii update [package...|type:] [--refresh] [--check]
ii update --all [--refresh] [--check]
```

```bash
sudo ii update             # native system only
sudo ii update --all       # every supported source
ii update --all --check    # read-only discovery
ii update ii
ii update git:
ii git:                 # shorthand for update --refresh git:
```

`update` defaults to the native system only. `--all` is required to select
every source and cannot be combined with package names. A source selector
updates only that source. `--check` discovers pending updates without applying
them. Native `--check` is read-only and reports against the last refreshed
package databases; use `ii update --refresh --check` (or `sudo ii refresh sys:`
first) for the latest remote state. Native and cross-format transactions are
confirmed by the native package manager, Flatpak owns its transaction, and ii
confirms ii-managed replacements. With `--non-interactive`, pass `-y`/`--yes`
so the native package manager can proceed without prompting.

### refresh

Default refreshes **ii-managed** repos (deb/rpm/tar/zst metadata) without root.
Native package manager cache (pacman/apt/dnf) runs only under `sudo`, or with
an explicit `sys:` filter.

```bash
ii refresh              # ii repos; native only if root
ii refresh rpm:         # ii RPM repos only
ii refresh deb:
ii refresh tar:
sudo ii refresh sys:    # native PM only
sudo ii refresh         # ii repos + native PM
```

### run

```bash
ii run <package> [--slot <name>] [--background]
ii run firefox@nightly
```

## Source-type prefixes

Canonical selectors: `sys`, `git`, `deb`, `rpm`, `tar`, `zst`, `app`, `fpk`.

Additive long-form synonyms (normalized to canonical): `system`/`native` -> `sys`, `tarball` -> `tar`, `appimage` -> `app`, `flatpak` -> `fpk`. Package-manager-specific selectors such as `apt:` and `dnf:` are rejected.

| Prefix | Install | Bulk update |
| --- | --- | --- |
| Native | `ii htop` | `ii sys:` |
| Git | `ii git:https://github.com/sharkdp/bat` | `ii git:` |
| URL | `ii url:https://example.com/app.tar.gz` | (reinstall) |
| Tarball package | `ii tar:vscode` | `ii tar:` |
| DEB | `ii deb:firefox` | `ii deb:` |
| RPM | `ii rpm:google-chrome-stable` | `ii rpm:` |
| ZST | `ii zst:package-name` | `ii zst:` |
| AppImage | `ii app:https://example.com/App.AppImage` | `ii app:` |
| Flatpak | `ii fpk:com.spotify.Client` | `ii fpk:` |

`tar:` is exclusively a source prefix. Runtime tool management uses `ii tool`.

## Query commands

JSON-capable commands: `list`, `info`, `search`, `history`, `status`, `repo list`, `repo status`.

When `--json` is set, valid JSON is emitted only on stdout and diagnostics go to stderr. Each payload includes `schema_version`.

### list / info / search / status

```bash
ii list [type_filter] [--name <text>] [--updates] [--slots] [--json]
ii info <package> [--json]
ii search <query> [--repo] [--json]
ii status [--json]
```

## Repositories

```bash
ii repo add <type> <name> <url> [options]
ii repo list [--json]
ii repo remove <name>
ii repo search <package>
ii repo sync
ii repo status [--json]
ii repo prune
```

## Tools (`ii tool`)

Slot-aware runtime tools (language runtimes and similar).

```bash
ii tool install <package> --version <VERSION> [--slot <SLOT>] [--url <URL>] [--checksum <SHA256>] [--checksum-url <URL>] [--no-default]
ii tool list [package]
ii tool run <name[@slot]> [args...] [--]
ii tool default <package> <slot>
ii tool prune [package] [--slot <SLOT>]
```

```bash
ii tool install go --version 1.21.5
ii tool run node@20 -- --version
ii tool default go 1.21
```

## Customize

Application customizations (display name, desktop file, hooks).

```bash
ii customize list
ii customize show <package>
ii customize set <package> [--custom-name <NAME>] [--custom-desktop <PATH>] [--post-hook <PATH>]
ii customize edit <package>
ii customize delete <package>
```

## Configuration (`ii config`)

Persistent application configuration on an allowlisted key model.

```bash
ii config get <key>
ii config set <key> <value>
ii config edit
ii config check
ii config show
```

Allowlisted keys include: `theme`, `output.style`, `loading_animation`, `dry_run`, `cache.directory`, `cache.auto_cleanup`, `cache.auto_cleanup_threshold`, `worker_user`.

`config show` labels file vs default sources and never prints secret values.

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
| `--json` | Stable JSON document on stdout (conflicts with `--plain`) |

Update undo and redo are replay-based: instead of retaining replaced files, ii re-installs the recorded before (undo) or after (redo) version from the original source. Git release, tar, and AppImage updates are reversed by fetching the recorded version from the source repository or direct URL; AppImage updates are only reversible when the recorded asset URL resolves to the exact installed version, otherwise the error explains why no version-pinned URL is available. Flatpak updates record the exact prior commit and are reversed with `flatpak update --commit=<hash>`; a plain update error also names the commit needed for manual recovery. Cross-package (DEB/RPM/ZST) updates are reversed by re-downloading the recorded artifact URL. The same journal recovery path covers interrupted replacement, undo, and redo operations. An undo without an explicit id skips and warns about managed updates that cannot be replayed, then falls back to the next reversible operation.

Targeted native updates record exact before and after versions. Apt, DNF, Zypper, and APK attempt a version-specific repository install during undo; the `-y` / `--non-interactive` flags are forwarded to that package-manager downgrade command so scripted undo and redo do not block on its prompt. A package-manager solver can also downgrade dependencies, so review its transaction before confirming. The command fails with version-specific repository guidance if that version is unavailable. Pacman requires a retained package file and therefore reports the exact manual cache or archive action instead of claiming success. Full native upgrades are not automatically reversed because the backends cannot safely restore the complete prior transaction; they are skipped during undo and their errors identify the source, versions, and required recovery tool.

## Fix (recovery)

Clear common local package-manager problems without manual `rm` of lock files.

```bash
ii fix locks              # inspect locks (safe without root)
sudo ii fix locks         # remove only stale allowlisted locks
ii fix locks --dry-run    # report what would be removed
sudo ii fix locks -y      # remove stale locks without prompt
```

`ii fix locks` only considers allowlisted paths (`pacman` `db.lck`, `dpkg`/`apt` locks, `rpm` `.rpm.lock`). It never removes a lock while a process holds it open. After clearing a stale lock, retry the original command (for example `sudo ii refresh`).

## Build and utility

```bash
ii build <path-to-PKGBUILD> [--install]
ii cleanup [--all] [--expired] [--downloads] [--git] [--repo]
ii demo [--animation <NAME>] [--process <TYPE>] [--name <NAME>]
```

## Self-uninstall

```bash
ii self-uninstall [-y|--yes] [--purge]
```

## Environment variables

Full list: [configuration](configuration.md#environment-variables).

| Variable | Role | Default |
| --- | --- | --- |
| `RUST_LOG` | Log level | `info` |
| `II_CONFIG_DIR` | Config directory | `~/.config/ii/` |
| `II_THEME` | Theme | `default` |
| `II_CACHE_DIR` | Cache directory | `~/.cache/ii/` |
| `II_ALLOW_HTTP` | Allow plain HTTP downloads | unset (HTTPS only) |
| `NO_COLOR` | Disable color | unset |

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | General error |
| 2 | Invalid usage / validation |
| 3 | Package not found |
| 4 | Build failed |
| 5 | Download failed |
| 6 | Verification failed |

## Completions

`ii completions bash|zsh|fish|tlsh` writes the bundled script to stdout.
The `tlsh` asset uses TLPS v0.3.0 syntax. Its named `completion` constant is
the implicit root value, and the final `default completion;` declaration
selects the convenience default without replacing the root.
`ii completions tlsh --workspace <WORKSPACE>` installs the TLPS v0.3.0 asset
in a workspace-scoped completion directory.

Last reviewed: 2026-08-27
