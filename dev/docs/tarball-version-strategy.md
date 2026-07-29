# Tarball Version Detection Strategy

How ii discovers a version for tarball repository packages without always downloading the full archive.

## Approach order

1. **URL redirect (fast)**  
   HEAD request, follow redirects (up to 5), parse version from final path.  
   Example: `.../download/v2.0.0/package.tar.gz` → `2.0.0`

2. **Content-Disposition (fast)**  
   Parse filename from headers for semver or long build numbers.  
   Example: `filename="vscode-1.85.0.tar.gz"` → `1.85.0`

3. **HTML scrape (slow)**  
   Fetch listing page (cap ~1MB, ~15s timeout), find archive links with version patterns.  
   Formats: `.tar.gz`, `.tar.bz2`, `.tar.xz`, `.zip`

Returns error only if all three fail.

## Version patterns

- Semantic: `1.2.3`, `2.0.0-beta`, `3.1.0-rc1`
- Build numbers: long digit runs (for example `1707999370`)

```regex
r"-(\d+\.\d+\.\d+(?:-[a-zA-Z0-9]+)?)"
```

## Cost

| Approach | Speed | Bandwidth | Reliability |
| --- | --- | --- | --- |
| URL redirect | Fast | Low | Medium |
| Headers | Fast | Low | High |
| HTML scrape | Slow | Medium | High |

## Usage

Used when refreshing tarball repo metadata (for example `ii refresh tar:`). Results respect cache TTLs (`repo_metadata_ttl` / related cache settings in [configuration](../../docs/reference/configuration.md)).

| Source example | Typical approach | Result shape |
| --- | --- | --- |
| GitHub release redirect | URL | `1.85.0` |
| VS Code direct download | Header | build id or semver |
| Directory listing | HTML | scraped semver |

Last reviewed: 2026-07-17
