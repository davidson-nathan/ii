# Git Release Installation

Install release assets from GitHub and GitLab with platform-aware asset selection.

| Platform | URL format |
| --- | --- |
| GitHub | `git:https://github.com/OWNER/REPO` |
| GitLab | `git:https://gitlab.com/GROUP/PROJECT` |

```bash
ii git:https://github.com/sharkdp/bat
ii git:https://github.com/sharkdp/bat --version v0.26.1
ii git:https://github.com/OWNER/REPO --prerelease
```

What you see: a short install operation (package, version, source, slot, target, asset),
then phase lines (`:: Downloading...`, extract/link/record as needed), and a stable
final line `Installed <name> <version> (git)`.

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
ii run lazygit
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
export GITLAB_TOKEN="your_token_here"   # private GitLab repos
```

## Troubleshooting

**No suitable asset**

```bash
ii search git:https://github.com/OWNER/REPO
ii git:https://github.com/OWNER/REPO --asset "asset-name.tar.gz"
ii git:https://github.com/OWNER/REPO --format tar.xz
```

**Wrong architecture**

```bash
ii git:https://github.com/OWNER/REPO --arch aarch64
```

## Examples

```bash
ii git:https://github.com/sharkdp/bat
ii git:https://github.com/jesseduffield/lazygit
ii git:https://github.com/starship/starship --libc musl
ii git:https://github.com/BurntSushi/ripgrep --cli
```

---

| Previous | Next |
| :--- | ---: |
| [URL installation](url-install.md) | [Tarball packages](tarball.md) |

Last reviewed: 2026-07-29
