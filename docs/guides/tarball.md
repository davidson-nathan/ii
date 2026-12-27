# Tarball Packages

Install pre-built binaries from configured tarball repositories. For runtimes, see [Language toolchains](language-toolchains.md).

| Format | Extension |
| --- | --- |
| Gzip | `.tar.gz` / `.tgz` |
| XZ | `.tar.xz` |
| Bzip2 | `.tar.bz2` / `.tbz2` |
| Zstd | `.tar.zst` / `.tzst` |

```bash
ii tar:package-name --checksum "$SHA256"
```

## Repositories

Set `SHA256` to the trusted digest for the archive being installed. Use the
new archive digest when reinstalling a newer version.

```bash
ii repo add tarball <name> <url> [--archive-type <type>]
```

| Option | Required | Description |
| --- | --- | --- |
| `<name>` | Yes | Repository id |
| `<url>` | Yes | HTTPS URL to the archive |
| `--archive-type` | No, defaults to `tar.gz` | `tar.gz`, `tar.xz`, `tar.bz2`, ... |

```bash
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz
ii refresh
ii tar:vscode --checksum "$SHA256"
```

## Paths and desktop

| Context | App directory | Launcher |
| --- | --- | --- |
| User | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

Ensure `~/.local/bin` is on `PATH` for user installs.

```bash
ii tar:vscode --checksum "$SHA256" --desktop
ii tar:vscode --checksum "$SHA256" --cli
ii tar:vscode --checksum "$SHA256"                 # interactive default
```

Desktop entries: `~/.local/share/applications/` (user) or `/usr/local/share/applications/` (system).

## App customization

```bash
ii customize set vscode --custom-name "Visual Studio Code" --post-hook ~/.config/ii/hooks/vscode-post.sh
ii tar:vscode --checksum "$SHA256"
```

Format details: [configuration](../reference/configuration.md#app-configuration).

## Update and remove

```bash
ii tar:vscode --checksum "$SHA256"
ii tar:vscode --checksum "$SHA256" --slot insiders
ii remove vscode
ii remove vscode@insiders
ii remove vscode --all-slots
```

## Troubleshooting

```bash
ls -l ~/.local/bin/vscode
ls -la ~/.local/share/ii/apps/vscode/
ls ~/.local/share/applications/vscode.desktop
update-desktop-database ~/.local/share/applications/
```

[Documentation index](../README.md)
