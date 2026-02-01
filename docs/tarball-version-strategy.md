# Tarball Version Detection Strategy

## Overview

The tarball version detection system uses a **three-approach fallback strategy** to reliably extract version information from various tarball providers. Each provider may expose version information differently, so the system tries multiple approaches in order of efficiency.

## Strategy Order

### Approach 1: URL-Based Extraction (Fastest)
**Method**: `try_url_based_extraction()`

- Sends a HEAD request to the repository URL
- Follows HTTP redirects (up to 5)
- Extracts version from the final URL path
- Also checks intermediate redirect locations

**Example URLs that work:**
- `https://example.com/downloads/myapp-1.2.3.tar.gz` → extracts `1.2.3`
- `https://github.com/user/repo/releases/download/v2.0.0/package.tar.gz` → extracts `2.0.0`

**Best for:** Repositories that include version numbers in their download URLs or redirect chains.

---

### Approach 2: Header-Based Extraction (VSCode Approach)
**Method**: `try_header_based_extraction()`

- Sends a HEAD request to the repository URL
- Inspects the `Content-Disposition` header
- First attempts to extract semantic version (e.g., `1.2.3`)
- Falls back to build number extraction (e.g., `1707999370`)

**Example headers that work:**
```
Content-Disposition: attachment; filename="code-stable-x64-1707999370.tar.gz"
```
→ Extracts build number: `1707999370`

```
Content-Disposition: attachment; filename="vscode-1.85.0.tar.gz"
```
→ Extracts semantic version: `1.85.0`

**Best for:** 
- VSCode and similar Electron apps that use build numbers
- Direct download endpoints that provide filename in headers
- Packages that don't expose version in URL

---

### Approach 3: HTML Scraping (Most Thorough)
**Method**: `check_version_scraping()`

- Sends a GET request to download the repository page
- Parses HTML to find links to tarball files
- Searches for version patterns in file links
- Supports `.tar.gz`, `.tar.bz2`, `.tar.xz`, and `.zip` archives

**Example pages that work:**
- Directory listing pages with file links
- Release pages with download links
- Repository indexes

**Best for:**
- Traditional file repositories
- Directory listings
- When URL and header approaches fail

**Note:** This approach has a 1MB download limit and 15-second timeout to prevent hanging on large pages.

---

## Fallback Behavior

The system tries each approach in sequence:

```
Approach 1 (URL)
    ↓ (fails)
Approach 2 (Headers)
    ↓ (fails)
Approach 3 (Scraping)
    ↓ (fails)
Error: All approaches failed
```

**Only returns an error if ALL THREE approaches fail.**

Each approach includes detailed logging:
- ✓ Success message when an approach works
- ✗ Failure message with error details when it fails
- Debug logs for troubleshooting

## Usage in `ii cross refresh`

The `CrossRefresher` uses this strategy to check for updates without downloading packages:

```rust
let handler = TarballHandler;
let version = handler.check_latest_version(repo).await?;
```

The version is then:
1. Cached locally (60-minute TTL)
2. Stored in cross-package history
3. Compared against installed versions to determine if updates are available

## Version Patterns Supported

### Semantic Versions
- `1.2.3`
- `2.0.0-beta`
- `3.1.0-rc1`

### Build Numbers
- `1707999370` (10+ digits)
- Used by VSCode and similar applications

### Regex Pattern
```rust
r"-(\d+\.\d+\.\d+(?:-[a-zA-Z0-9]+)?)"
```

## Error Handling

When all approaches fail, a comprehensive error message is returned:

```
Failed to determine version for <package> using all approaches:
1. URL-based extraction: Failed
2. Header-based extraction: Failed
3. HTML scraping: Failed
```

This helps with debugging and understanding why version detection failed.

## Performance Characteristics

| Approach      | Speed  | Bandwidth | Reliability |
| ------------- | ------ | --------- | ----------- |
| URL-Based     | ⚡ Fast | Low       | Medium      |
| Header-Based  | ⚡ Fast | Low       | High        |
| HTML Scraping | 🐢 Slow | Medium    | High        |

The strategy prioritizes speed by trying the fastest approaches first, falling back to slower methods only when necessary.

## Examples

### Example 1: Traditional Repository
```
URL: https://ftp.gnu.org/gnu/vim/
Approach 1: Fails (no version in URL)
Approach 2: Fails (no Content-Disposition)
Approach 3: Success! Scrapes page, finds "vim-9.0.2167.tar.gz"
Result: 9.0.2167
```

### Example 2: GitHub Releases
```
URL: https://github.com/microsoft/vscode/releases/latest
Approach 1: Success! Redirects to "tag/v1.85.0"
Result: 1.85.0
```

### Example 3: VSCode Direct Download
```
URL: https://update.code.visualstudio.com/latest/linux-x64/stable
Approach 1: Fails (no version in URL)
Approach 2: Success! Content-Disposition: "code-stable-x64-1707999370.tar.gz"
Result: 1707999370
```

## Configuration

Version detection is automatically applied to all tarball repositories configured in `~/.config/ii/config.toml`:

```toml
[[repos]]
name = "vscode"
url = "https://update.code.visualstudio.com/latest/linux-x64/stable"
repo_type = { tarball = { archive_type = "tar.gz", install_path = "/opt/vscode" } }
```

## Testing

Unit tests verify version extraction from URLs:

```bash
cargo test repo::tarball
```

## Future Enhancements

Potential improvements:
- Support for JSON API responses
- Custom regex patterns per repository
- Parallel execution of approaches (with first-success wins)
- Machine learning to predict best approach per repository
