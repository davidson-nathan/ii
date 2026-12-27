# Slots and Version Management

Keep multiple versions of the same package side by side.

## Install

```bash
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61
ii app:https://example.com/app.AppImage --slot stable --checksum "$SHA256"
ii url:https://example.com/app-1.0.tar.gz --slot v1 --checksum "$SHA256"
```

For URL and AppImage examples, replace each URL and set `SHA256` to the trusted digest of the artifact before running its command.

Without `--slot`, ii uses the `default` slot.

## Run and remove

```bash
ii run lazygit
ii run lazygit@v0.60
ii run lazygit --slot v0.60

ii remove lazygit@v0.60
ii remove lazygit --all-slots
```

## Naming

| Slot | Launcher | Example |
| --- | --- | --- |
| `default` | `<package>` | `lazygit` |
| Named | `<package>-<slot>` | `lazygit-v0.60` |

Slot names: alphanumeric, dashes, underscores, dots. `default` is reserved. Names can contain up to 50 characters.

## Source support

| Source | Slots |
| --- | --- |
| Git (tar/AppImage assets) | Yes |
| URL | Yes |
| AppImage | Yes |
| Tarball packages | Yes |
| Native | No |
| Flatpak | No |
| Cross-format (deb/rpm/zst) | No |
| Git (deb/rpm assets) | No |

Cross-format packages install via native package managers, which allow one version per package name. For unsupported sources, ii can warn and ignore `--slot`. Check the source and asset format before installing.

## List

```bash
ii list --slots
ii list --name lazygit --slots
```

[Documentation index](../README.md)
