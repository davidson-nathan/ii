# AppImage Packages

Install and manage AppImage packages with tracked metadata, slot support, and desktop integration.

## Install

```bash
ii appi:https://example.com/MyTool-x86_64.AppImage
ii appi:https://example.com/MyTool-x86_64.AppImage --slot nightly
```

During installation, ii:
1. Downloads the AppImage to managed storage
2. Sets executable permissions
3. Creates a launcher symlink in `PATH`
4. Generates a `.desktop` entry
5. Records metadata in the history database

### Desktop Integration

```bash
ii appi:https://example.com/App.AppImage --desktop   # Create app launcher entry
ii appi:https://example.com/App.AppImage --cli        # Skip app launcher entry
```

## Update

AppImage packages support update checking via HTTP HEAD requests to the original source URL:

```bash
# Update all AppImage packages
ii update appimage:

# Or via shortcut
ii appimage:
```

ii compares the remote version (from filename) against the installed version and downloads the replacement if newer.

> Updates require the original source URL to be an **HTTPS** URL (plain HTTP is rejected unless `II_ALLOW_HTTP` is set). Locally installed AppImages can't be auto-updated.

## Remove

```bash
ii remove mytool
ii remove mytool@nightly
ii remove mytool --all-slots
```

Removal cleans up the launcher, desktop entry, and managed storage.

## Slots

AppImage packages support slots for side-by-side versions:

```bash
ii appi:https://example.com/App-1.0.AppImage --slot v1
ii appi:https://example.com/App-2.0.AppImage --slot v2

ii run app@v1
ii run app@v2
```

## Installation Paths

| Context | AppImage Storage | Launcher |
| --- | --- | --- |
| User (non-root) | `~/.local/share/ii/appimage/` | `~/.local/bin/<name>` |
| Root/System | `/opt/ii/appimage/` | `/usr/local/bin/<name>` |

## Version Detection

ii parses the AppImage filename to extract version info. Recognized patterns:

```
<name>-<version>-<arch>.AppImage
<name>-<version>.AppImage
```

Recognized architectures: `x86_64`, `amd64`, `aarch64`, `arm64`, `armv7l`, `i386`, `ppc64le`, `riscv64`.

## Notes

- Slot support works for URL-sourced AppImages
- Prefer user-local installs unless system-wide access is needed
- Git release AppImage assets also support slots via `git:` URLs — see [Git Releases](git-releases.md)

---

<div align="center">

**[← URL Installation](url-install.md)** · **[Slots & Versioning →](slots.md)**

</div>
