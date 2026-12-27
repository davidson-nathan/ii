# Tarball Packages

Pre-built binaries from tarball archives. For runtimes, see [language toolchains](language-toolchains.md).

| Format | Extension |
| --- | --- |
| Gzip | `.tar.gz` / `.tgz` |
| XZ | `.tar.xz` |
| Bzip2 | `.tar.bz2` / `.tbz2` |
| Zstd | `.tar.zst` / `.tzst` |

```bash
ii tar:package-name
```

What you see: install operation (package, version, repo, slot, target, archive name),
then phase lines (`:: Downloading...`, `:: Extracting...`, `:: Linking...`,
`:: Recording...`), ending with `Installed <name> <version> (tar)`.

## Repositories

```bash
ii repo add tarball <name> <url> --archive-type <type>
```

| Option | Required | Description |
| --- | --- | --- |
| `<name>` | Yes | Repository id |
| `<url>` | Yes | HTTPS URL to the archive |
| `--archive-type` | Yes | `tar.gz`, `tar.xz`, `tar.bz2`, ... |

```bash
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz
ii refresh
ii tar:vscode
```

## Paths and desktop

| Context | App directory | Launcher |
| --- | --- | --- |
| User | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

Ensure `~/.local/bin` is on `PATH` for user installs.

```bash
ii tar:vscode --desktop
ii tar:vscode --cli
ii tar:vscode                 # interactive default
```

Desktop entries: `~/.local/share/applications/` (user) or `/usr/local/share/applications/` (system).

## App customization

```bash
ii customize set vscode --custom-name "Visual Studio Code" --post-hook ~/.config/ii/hooks/vscode-post.sh
ii tar:vscode
```

Format details: [configuration](../reference/configuration.md#application-customization).

## Update and remove

```bash
ii tar:vscode
ii tar:vscode --slot insiders
ii remove vscode
ii remove vscode@insiders
ii remove vscode --all-slots
```

## Troubleshooting

```bash
cat ~/.local/bin/vscode
ls -la ~/.local/share/ii/apps/vscode/
ls ~/.local/share/applications/vscode.desktop
update-desktop-database ~/.local/share/applications/
```

---

| Previous | Next |
| :--- | ---: |
| [Git releases](git-releases.md) | [AppImage](appimage.md) |

Last reviewed: 2026-07-29
