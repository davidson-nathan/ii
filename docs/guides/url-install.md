# URL Installation

Install from a direct download URL without configuring a repository.

## Supported formats

Detected from extension or magic bytes:

| Format | Extensions |
| --- | --- |
| Gzip tarball | `.tar.gz`, `.tgz` |
| XZ tarball | `.tar.xz` |
| Bzip2 tarball | `.tar.bz2`, `.tbz2` |
| Zstd tarball | `.tar.zst`, `.tzst` |
| AppImage | `.AppImage` |
| DEB | `.deb` |
| RPM | `.rpm` |

URLs without a clear extension (query strings, generic paths) use magic-byte detection after download.

## Usage

Replace the example URLs and set `SHA256` to the trusted digest of each
artifact. See [Signing and verification](../signing-keys.md).

```bash
ii url:https://example.com/app-1.0.0-x86_64-linux.tar.gz --checksum "$SHA256"
ii url:https://example.com/downloads/v2/tool-x86_64.AppImage --checksum "$SHA256" --name mytool
ii url:https://example.com/app.tar.gz --checksum "$SHA256" --desktop
ii url:https://example.com/app.tar.gz --checksum "$SHA256" --cli
```

### Slots

Set `SHA256_V1` and `SHA256_V2` to the trusted digests of the respective archives.

```bash
ii url:https://example.com/app-1.0.tar.gz --checksum "$SHA256_V1" --name app --slot v1
ii url:https://example.com/app-2.0.tar.gz --checksum "$SHA256_V2" --name app --slot v2
ii run app@v1
```

## Name detection

1. Last path segment
2. Skip generic segments (`stable`, `latest`, `download`, `releases`, ...)
3. Strip known extensions
4. Fall back to domain if needed

| URL | Detected name |
| --- | --- |
| `https://example.com/app-1.0.tar.gz` | `app-1.0` |
| `https://example.com/downloads/tool-v2.AppImage` | `tool-v2` |
| `https://go.dev/dl/go1.22.5.linux-amd64.tar.gz` | `go1.22.5.linux-amd64` |

Use `--name` when the URL yields a bad name.

## Paths

| Context | App directory | Launcher |
| --- | --- | --- |
| User | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

## Cache, update, remove

Direct URL installations have no automatic update channel. Reinstall with the new URL and its checksum:

```bash
ii url:https://example.com/app-2.0.tar.gz --checksum "$SHA256"
ii remove <package>
ii remove <package>@<slot>
ii remove <package> --all-slots
```

## Security

- **HTTPS required** by default (plain HTTP rejected)
- Archive path traversal blocked during extract
- As root, downloads run in an unprivileged worker
- Existing installs backed up before replace; restored on failure

Trusted HTTP mirrors only:

```bash
II_ALLOW_HTTP=1 ii url:http://mirror.local/package.tar.gz --checksum "$SHA256"
```

[Documentation index](../README.md)
