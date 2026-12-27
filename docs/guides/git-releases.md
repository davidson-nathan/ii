# Git Release Installation

Install release assets from GitHub and GitLab with platform-aware asset selection.
Downloads require a matching release checksum or an explicit `--checksum <sha256>`.

| Platform | URL format |
| --- | --- |
| GitHub | `git:https://github.com/OWNER/REPO` |
| GitLab | `git:https://gitlab.com/GROUP/PROJECT` |

```bash
ii git:https://github.com/sharkdp/bat
ii git:https://github.com/sharkdp/bat --version v0.26.1
ii git:https://github.com/OWNER/REPO --prerelease
```

## Asset selection

Auto-detected:

- **Architecture**: x86_64, aarch64, armv7l, armhf, i686
- **Libc**: gnu or musl
- **Format**: tar.gz, tar.xz, tar.bz2, tar.zst, zip, rpm, deb, AppImage

```bash
ii git:https://github.com/OWNER/REPO --format tar.gz
ii git:https://github.com/OWNER/REPO --asset "linux-amd64.tar.gz"
ii git:https://github.com/OWNER/REPO --asset 3
ii git:https://github.com/OWNER/REPO --arch aarch64
ii git:https://github.com/OWNER/REPO --libc musl
```

## Multi-binary packages

```bash
ii git:https://github.com/davidson-nathan/tulipscript                 # primary binary
ii git:https://github.com/davidson-nathan/tulipscript --component garden
ii git:https://github.com/davidson-nathan/tulipscript --link-all
```

| Method | Use case |
| --- | --- |
| Default | Single app binary |
| `--component` | One tool from a suite |
| `--link-all` | Full toolchain |

## Slots

```bash
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61
ii run lazygit@v0.61
ii run lazygit@v0.60
```

Slots apply to tar/AppImage assets only. DEB/RPM assets go through the native PM and do not support slots.

## Desktop integration

```bash
ii git:https://github.com/OWNER/REPO --desktop
ii git:https://github.com/OWNER/REPO --cli
ii git:https://github.com/OWNER/REPO              # interactive default
```

## Paths

| Context | App directory | Launcher |
| --- | --- | --- |
| User | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

## Caching and update

Git metadata: `<cache_dir>/git-metadata/`. TTLs: [configuration](../reference/configuration.md).

```bash
ii cleanup --git
ii cleanup --expired --git

ii git:https://github.com/OWNER/REPO              # reinstall latest
ii git:https://github.com/OWNER/REPO --slot nightly
ii update git:
```

## Rate limits

```bash
export GITHUB_TOKEN="your_token_here"
```

For GitHub, ii also accepts `II_GITHUB_TOKEN`. Keep tokens out of shell history and shared logs.

## Troubleshooting

**No suitable asset**

Inspect the release assets on the hosting site, then select an exact name or format. Replace the placeholders below.

```bash
ii git:https://github.com/OWNER/REPO --asset "asset-name.tar.gz"
ii git:https://github.com/OWNER/REPO --format tar.xz
```

**Wrong architecture**

```bash
ii git:https://github.com/OWNER/REPO --arch aarch64
```

[Documentation index](../README.md)
