# AppImage Packages

Install and manage AppImages with tracked metadata, slots, and desktop integration.

Canonical prefix: **`app:`**.

## Install

Replace the example URL with the download URL and set `SHA256` to its trusted 64-digit SHA-256 digest. Use the digest for the specific artifact in each example. See [Signing and verification](../signing-keys.md).

```bash
ii app:https://example.com/MyTool-x86_64.AppImage --checksum "$SHA256"
ii app:https://example.com/MyTool-x86_64.AppImage --checksum "$SHA256" --slot nightly
```

By default, ii creates a launcher and a desktop entry. Use `--cli` to skip
the desktop entry or `--desktop` to request it explicitly.

```bash
ii app:https://example.com/App.AppImage --checksum "$SHA256" --desktop
ii app:https://example.com/App.AppImage --checksum "$SHA256" --cli
```

## Update

Update AppImages from their original source URL:

```bash
ii update app: --checksum "$SHA256"
ii app: --checksum "$SHA256" # shortcut: refresh and update AppImages
```

Use the digest of the new artifact and update files with different digests
separately. Updates require a remote URL over HTTPS, unless
`II_ALLOW_HTTP` is enabled.

## Remove

```bash
ii remove mytool
ii remove mytool@nightly
ii remove mytool --all-slots
```

Cleans launcher, desktop entry, and managed storage.

## Slots

Set `SHA256_V1` and `SHA256_V2` to the trusted digests of the respective AppImages.

```bash
ii app:https://example.com/App-1.0.AppImage --checksum "$SHA256_V1" --slot v1
ii app:https://example.com/App-2.0.AppImage --checksum "$SHA256_V2" --slot v2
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

[Documentation index](../README.md)
