# Slots and Version Management

Keep multiple versions of the same package side by side.

## Install

```bash
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61
ii app:https://example.com/app.AppImage --slot stable
ii url:https://example.com/app-1.0.tar.gz --slot v1
```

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

Slot names: alphanumeric, dashes, underscores, dots. `default` is reserved.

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

Cross-format packages install via native package managers, which allow one version per package name. Unsupported sources return a validation error if `--slot` is set.

## List

```bash
ii list --slots
ii list --name lazygit --slots
```

---

| Previous | Next |
| :--- | ---: |
| [AppImage](appimage.md) | [Repository management](repo-management.md) |

Last reviewed: 2026-07-29
