# Command Reference

CLI reference for ii. Angle-bracketed values are placeholders. Replace them before running a command. Examples using `$SHA256` require a trusted digest for the specific artifact. See [configuration](configuration.md) and [permissions](permissions.md).

## Quick reference

| Task | Command |
| --- | --- |
| Install native package | `sudo ii install <package>` |
| Install GitHub release | `ii git:https://github.com/<owner>/<repo>` |
| Install GitLab release | `ii gitlab:<group>/<repo>` |
| Install GitHub by shorthand | `ii github:<owner>/<repo>` |
| Install Flatpak | `ii fpk:com.spotify.Client` |
| Install AppImage | `ii app:https://example.com/App.AppImage --checksum "$SHA256"` |
| Install from URL | `ii url:https://example.com/app.tar.gz --checksum "$SHA256"` |
| Install cross-distro | `sudo ii deb:firefox` |
| Remove a user-local package | `ii remove <package>` |
| Remove all slots | `ii remove <package> --all-slots` |
| Update native system | `sudo ii update` |
| Update every source | `ii update --all` |
| Check for updates | `ii update --all --check` |
| Update by type | `ii update git:` or `ii git:` |
| Search | `ii search <query>` |
| List | `ii list` |
| Package detail | `ii info <package>` |
| System overview | `ii status` |
| Clear stale PM locks | `sudo ii fix locks` |
| History | `ii history` |
| Undo / redo | `ii undo` / `ii redo` |
| Add repo | `ii repo add deb <name> <url> --dist <dist> --component <main>` |
| Language toolchains | `ii lang install go --version 1.21.5` |
| Customization | `ii customize set <package> --custom-name "..."` |
| Configuration | `ii config show` |
| Uninstall ii | `ii self-uninstall` |
| Get help | `ii` or `ii --help` |

Running `ii` without arguments prints help.

## Contents

- [Global options](#global-options)
- [Output style](#output-style)
- [install, remove, purge, update, refresh, run](#install-remove-purge-update-refresh-run)
- [Source-type prefixes](#source-type-prefixes)
- [Query commands](#query-commands)
- [Repositories](#repositories)
- [Languages (`ii lang`)](#languages-ii-lang)
- [Customize](#customize)
- [Configuration (`ii config`)](#configuration-ii-config)
- [History](#history)
- [Fix (recovery)](#fix-recovery)
- [Build and utility](#build-and-utility)
- [Self-management](#self-management)
- [Database management](#database-management)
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
| `--database <NAME>` | Select a registered database for this invocation |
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

Warnings and errors go to stderr. Query results go to stdout.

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
Remote URL and AppImage downloads require a checksum. Git and tarball downloads
also require one unless the source supplies it. See [Signing and verification](../signing-keys.md).

```bash
ii install <package> [package...] [options]
ii <package> [package...] [options]
```

| Option | Description |
| --- | --- |
| `--refresh` | Refresh relevant metadata before install |
| `--checksum <SHA256>` | Expected digest for a downloaded artifact |
| `--insecure` | Skip third-party artifact checksums and publisher signatures for this command (alias `--skip-verification`). Conflicts with `--checksum`. |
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
ii apt:curl                  # requires APT as the native manager
ii git: owner/repo           # spaced selector
ii git:owner/repo           # defaults to GitHub
ii github:owner/repo         # GitHub only
ii gitlab:group/repo         # GitLab only
ii ri curl                   # install --refresh curl
ii install --refresh curl
ii git:https://github.com/sharkdp/bat --format tar.gz
ii git:https://github.com/jesseduffield/lazygit --slot nightly
```

### remove / purge

```bash
ii remove <package> [package...] [--all-slots]
ii purge <package> [package...] [--all-slots]
```

### update

```bash
ii update [package...|type:] [--refresh] [--check] [--checksum <SHA256>] [--insecure]
ii update --all [--refresh] [--check]
```

```bash
sudo ii update           # Native system packages
ii update --all          # All eligible sources, including standalone ii
ii update --all --check # Check for updates
ii update ii
ii update git:
ii git:                 # shorthand for update --refresh git:
ii ru git:              # same operation
```

`update` defaults to the native system only. `--all` is required to select
every source and cannot be combined with package names. A source selector
updates only that source. `--all` includes the running standalone installation
when it has a valid installation receipt. Distribution-owned installations are
updated through their package manager. Managed language slots are checked
individually, and non-default slots retain their selection status.

Run `ii update --all` as your normal user to include user-local installations.
Native package-manager commands request sudo when needed. Root-owned standalone
ii installations request sudo for self-update when their executable and path
are safe to elevate. Other system-owned ii-managed files may still require root.
Review the selected database and scope before using sudo.

`--check` discovers pending updates without applying them. Native checks report
against the last refreshed package databases. Add `--refresh` to explicitly
refresh metadata first, including with `--check`. `--dry-run` prevents
refresh, cleanup and update history writes. `--checksum` requires one
downloadable package target. Native and cross-format transactions are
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

Source selectors include `sys`, `git`, `github`, `gitlab`, `deb`, `rpm`, `tar`, `zst`, `app`, `fpk`, `url` and `lang`. Use a selector without a package name to update a source where supported. Direct URLs are install-only.

`github:` selects GitHub releases and `gitlab:` selects GitLab releases. Both accept repository paths or matching HTTPS URLs. `git:` accepts supported Git release URLs and selects both GitHub and GitLab for bulk updates and listing. The `git:owner/repo` shorthand defaults to GitHub.

Descriptive aliases normalize to the canonical selector. `system` and `native` mean `sys`, `tarball` means `tar`, `appimage` means `app`, and `flatpak` means `fpk`.

Native manager selectors `apt:`, `dnf:`, `pac:` / `pacman:`, `zypper:` and `apk:` require the matching native backend. A mismatch fails before the command runs. Use `deb:` or `rpm:` for cross-distro package installation.

Both `ii apt:curl` and `ii apt: curl` install through APT on an APT system. A bare `ii apt:` expands to `ii update --refresh sys:` after the backend check. The same selector checks apply to explicit commands, including `update`, `refresh` and `list`.

The command shortcuts `ri` and `ru` expand to `install --refresh` and `update --refresh`. They accept the corresponding command options. Existing aliases include `i` / `add`, `rm`, `up`, `sync`, `s`, `ls`, `log` and `clean`.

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

`tar:` is exclusively a source prefix. Language toolchains use `ii lang` or `lang:`.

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

## Languages (`ii lang`)

Manage language-owned toolchains and their slots. See the [language guide](../guides/language-toolchains.md) for provider availability and scope.

```bash
ii lang install <language> [--version <VERSION>] [--provider <PROVIDER>] [--slot <SLOT>]
ii lang remove <language[@slot]>
ii lang update <language[@slot]>
ii lang list [--json]
ii lang info <language> [--json]
ii lang default <language> <slot>
ii lang tool <language[@slot]> -- [args...]
ii lang shell-init <bash|zsh|fish>
```

```bash
ii lang install go --version 1.22.5 --slot 1.22
ii lang tool go -- version
ii lang default go 1.22
ii lang tool go@1.22 -- build ./...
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

Undo and redo replay recorded versions when the original source can supply
them. Inspect the operation with `ii history show <id>` first.

- Git, tar and AppImage updates need a version-pinned source. A rolling
  AppImage URL may not be reversible.
- Flatpak updates can be reversed using the recorded commit.
- Cross-format updates re-download the recorded artifact.
- Targeted native downgrades depend on the package manager and available
  versions. Review its proposed transaction because dependencies may also
  change. Pacman requires a retained package file.
- Full native upgrades cannot be automatically reversed. The error identifies
  the recovery information available.

Without an ID, `ii undo` may skip operations that cannot be reversed. Specify
an ID to target a particular operation.

## Fix (recovery)

Inspect or remove stale package-manager locks:

```bash
ii fix locks --dry-run    # inspect without removing locks
sudo ii fix locks         # remove only stale allowlisted locks
sudo ii fix locks -y      # remove stale locks without prompt
```

`ii fix locks` only removes supported locks that no process holds open.
Retry the original command after clearing a stale lock.

## Build and utility

```bash
ii build <path-to-PKGBUILD> [--install]
ii cleanup [--all] [--expired] [--downloads] [--git] [--repo]
ii demo [--animation <NAME>] [--process <TYPE>] [--name <NAME>]
```

## Self-management

```bash
ii self-info --json
ii update ii --check
ii --dry-run update ii
ii update ii
ii self-rollback --dry-run
ii self-rollback
```

Standalone updates and rollback require a matching receipt and write access to
the binary directory. Update package-manager installations through their
package manager.

Rollback checks database compatibility. See
[Database management](../guides/database-management.md) before downgrading.

### Uninstall

```bash
ii self-uninstall [-y|--yes] [--purge]
```

## Database management

Inspect the selected SQLite database before making changes. See [Database management](../guides/database-management.md) for backup and recovery guidance.

```bash
ii db status --json
ii db list
ii db list --json
ii db backup /path/to/backup.db
ii db restore /path/to/backup.db --dry-run
ii db restore /path/to/backup.db
# Or choose a new destination
ii db restore /path/to/backup.db --to /path/to/restored.db
ii db create work /path/to/work.db
ii db use work
ii --database work db status
ii db use standard
```

The list shows the active selection and saved default. Use `db add <name> <path>`
to register a database and `db use <name>` to change the default.
`--database <name>` selects a database for one command. Use `--database standard`
to select the standard path for one command.

After an ii update, supported databases are upgraded automatically when ii opens
them, unless held after a downgrade. Databases from before v0.2.0 are unsupported. Use `ii db upgrade --all --dry-run` for an
optional preview of the standard and registered databases. Use
`ii db upgrade --all` to migrate them in advance. Restores never overwrite
existing files.
A downgrade can discard verification records and requires confirmation.
See [Database management](../guides/database-management.md) for recovery
instructions.

## Environment variables

Full list: [configuration](configuration.md#environment-variables).

| Variable | Role | Default |
| --- | --- | --- |
| `II_DATABASE_PATH` | Override the standard database path | `~/.local/share/ii/ii.db` in user mode |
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
| 26 | Required artifact verification information is missing |

## Completions

`ii completions bash|zsh|fish|tlsh` writes the bundled script to stdout.
`ii completions tlsh --workspace <WORKSPACE>` installs workspace-scoped tlsh completion. Add `--force` to replace a different existing completion.

[Documentation index](../README.md)


## Publisher trust

Use `ii trust add`, `list`, `show`, `revoke`, `remove` and `mode` to manage
[adaptive verification](../signing-keys.md#adaptive-verification).
