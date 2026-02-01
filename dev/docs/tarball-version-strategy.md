# Tarball Version Detection Strategy

## Overview

The tarball version detection system uses a three-approach fallback strategy to extract version information from various tarball providers.

## Strategy Order

### Approach 1: URL-Based Extraction (Fastest)

Sends a HEAD request to the repository URL, follows HTTP redirects (up to 5), and extracts version from the final URL path.

**Example:**
```
https://github.com/user/repo/releases/download/v2.0.0/package.tar.gz → 2.0.0
```

### Approach 2: Header-Based Extraction

Inspects the `Content-Disposition` header for filename information. Extracts semantic versions or build numbers.

**Example:**
```
Content-Disposition: attachment; filename="code-stable-x64-1707999370.tar.gz" → 1707999370
Content-Disposition: attachment; filename="vscode-1.85.0.tar.gz" → 1.85.0
```

### Approach 3: HTML Scraping (Most Thorough)

Downloads the repository page (max 1MB, 15s timeout) and parses HTML to find links to tarball files with version patterns.

**Supported formats:** `.tar.gz`, `.tar.bz2`, `.tar.xz`, `.zip`

## Fallback Behavior

The system tries approaches in sequence (URL → Headers → Scraping). Only returns an error if all three approaches fail.

## Version Patterns

- **Semantic versions:** `1.2.3`, `2.0.0-beta`, `3.1.0-rc1`
- **Build numbers:** 10+ digit numbers (e.g., `1707999370`)

```regex
r"-(\d+\.\d+\.\d+(?:-[a-zA-Z0-9]+)?)"
```

## Performance

| Approach      | Speed  | Bandwidth | Reliability |
| ------------- | ------ | --------- | ----------- |
| URL-Based     | ⚡ Fast | Low       | Medium      |
| Header-Based  | ⚡ Fast | Low       | High        |
| HTML Scraping | 🐢 Slow | Medium    | High        |

## Usage

Used by `ii cross refresh` to check for updates without downloading full tarballs. Version information is cached for 1 hour.

```bash
ii cross refresh
```

## Examples

| Source            | Approach       | Result     |
| ----------------- | -------------- | ---------- |
| GitHub Releases   | URL redirect   | v1.85.0    |
| VSCode direct     | Header parsing | 1707999370 |
| GNU FTP directory | HTML scraping  | 9.0.2167   |
