# AppImage Packages

Install and manage AppImages with tracked metadata, slots, and desktop integration.

Canonical prefix: **`app:`**.

## Install

```bash
ii app:https://example.com/MyTool-x86_64.AppImage
ii app:https://example.com/MyTool-x86_64.AppImage --slot nightly
```

During install, ii shows an operation summary (package, source, slot, target, mode), then:

1. Downloads the AppImage to managed storage
2. Sets executable permissions
3. Creates a launcher symlink on `PATH`
4. Generates a `.desktop` entry (unless skipped)
5. Records metadata in history

Final line: `Installed <name> <version> (appimage)`.

```bash
ii app:https://example.com/App.AppImage --desktop
ii app:https://example.com/App.AppImage --cli
```

## Update

Updates use HTTP HEAD against the original source URL:

```bash
ii update app:
ii app:                 # shortcut: refresh+update AppImages
```

ii compares the remote version (from filename) to the installed version and replaces if newer.

Updates require the original source to be **HTTPS** (plain HTTP only with `II_ALLOW_HTTP`). Locally installed AppImages without a remote URL cannot auto-update.

## Remove

```bash
ii remove mytool
ii remove mytool@nightly
ii remove mytool --all-slots
```

Cleans launcher, desktop entry, and managed storage.

## Slots

```bash
ii app:https://example.com/App-1.0.AppImage --slot v1
ii app:https://example.com/App-2.0.AppImage --slot v2
ii run app@v1
ii run app@v2
```

## Paths

| Context | Storage | Launcher |
| --- | --- | --- |
| User | `~/.local/share/ii/appimage/` | `~/.local/bin/<name>` |
| System | `/opt/ii/appimage/` | `/usr/local/bin/<name>` |

## Version detection

Filename patterns:

```
<name>-<version>-<arch>.AppImage
<name>-<version>.AppImage
```

Architectures: `x86_64`, `amd64`, `aarch64`, `arm64`, `armv7l`, `i386`, `ppc64le`, `riscv64`.

## Notes

- Prefer user-local installs unless system-wide access is required
- Git release AppImage assets also support slots via `git:` (see [Git releases](git-releases.md))

---

| Previous | Next |
| :--- | ---: |
| [Tarball packages](tarball.md) | [Slots](slots.md) |

Last reviewed: 2026-07-29
