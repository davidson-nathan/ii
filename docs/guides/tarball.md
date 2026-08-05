# Tarball Packages

Pre-built binaries from tarball archives, plus language toolchain management via `ii tool`.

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

## Language toolchains (`ii tool`)

Built-in registries: Go (`go.dev`), Node.js (`nodejs.org`), Rust (`static.rust-lang.org`), Python (`python.org`).

```bash
ii tool install go --version 1.22.5
ii tool install nodejs --version 20.10.0 --slot lts
ii tool install rust --version 1.75.0 --slot stable --no-default
```

| Option | Description |
| --- | --- |
| `--version` | Required |
| `--slot` | Defaults to major.minor |
| `--url` | Override download URL |
| `--checksum` / `--checksum-url` | Integrity |
| `--no-default` | Do not set default slot |

```bash
ii tool list
ii tool list go
ii tool run go version
ii tool run go@1.21 version
ii tool default go 1.22
ii tool prune
ii tool prune go --slot 1.21
```

### Multi-version Go example

```bash
ii tool install go --version 1.21.0 --slot 1.21
ii tool install go --version 1.22.5 --slot 1.22
ii tool default go 1.22
ii tool run go@1.21 build -o app main.go
```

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
