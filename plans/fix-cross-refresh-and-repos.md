# Fix Plan: Cross Refresh and Repository Issues

## Overview
This plan addresses multiple issues with the `ii cross refresh` command and repository handling:
1. Loading progress showing 18% instead of 100% after last repo finishes
2. Debian repository parsing failing for Google Artifact Registry
3. Missing GPG key management for DEB repositories
4. RPM repository parsing still failing with XML namespace issues

## Current Issues

### Issue 1: Loading Progress Not Reaching 100%
**Symptom**: Progress shows 18% after last repo finishes instead of 100%
**Location**: `src/cross_refresher.rs`
**Root Cause**: The progress calculation may be using incorrect denominator or not updating after all repos complete

### Issue 2: Debian Repository 404 Error
**Symptom**: `antigravity ... FAILED: Failed to download repository metadata: HTTP 404 Not Found`
**Location**: `src/repo/deb.rs`
**Root Cause**: URL construction may be incorrect for Google Artifact Registry
**Expected URL**: `https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev/dists/antigravity-debian/main/binary-amd64/Packages`
**Current URL**: May be missing `/dists/` or other path components

### Issue 3: Missing GPG Key Management
**Symptom**: DEB repos require GPG keys but ii doesn't manage them
**Location**: New module needed
**Root Cause**: No GPG key storage or verification functionality
**Google Instructions**:
```bash
sudo mkdir -p /etc/apt/keyrings
curl -fsSL https://us-central1-apt.pkg.dev/doc/repo-signing-key.gpg | \
  sudo gpg --dearmor --yes -o /etc/apt/keyrings/antigravity-repo-key.gpg
echo "deb [signed-by=/etc/apt/keyrings/antigravity-repo-key.gpg] https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev/ antigravity-debian main" | \
  sudo tee /etc/apt/sources.list.d/antigravity.list > /dev/null
```

### Issue 4: RPM Repository Parsing Still Failing
**Symptom**: `mullvad ... FAILED: Failed to parse repository: Could not find primary.xml location in repomd.xml`
**Location**: `src/repo/rpm.rs`
**Root Cause**: XML namespace handling may still be incorrect despite previous fixes

## Detailed Fix Plan

### Fix 1: Loading Progress Calculation

**File**: `src/cross_refresher.rs`

**Changes**:
1. Ensure progress is calculated as `(completed_repos / total_repos) * 100`
2. Update progress display after ALL repos complete (including failed ones)
3. Add final progress update to 100% after loop completes
4. Ensure terminal width is properly calculated

**Code Changes**:
```rust
// After the loop, ensure 100% is shown
print!("\rRefreshing metadata from {} repositories... [{}] 100% ({}/{})\n",
       total_repos, "█".repeat(bar_width), total_repos, total_repos);
```

### Fix 2: Debian Repository URL Construction

**File**: `src/repo/deb.rs`

**Analysis**:
- Google Artifact Registry uses standard Debian repository structure
- URL format: `{base_url}/dists/{dist}/{component}/binary-{arch}/Packages`
- Current implementation may be missing `/dists/` prefix

**Changes**:
1. Verify URL construction in `fetch_metadata()`
2. Ensure proper path: `{base_url}/dists/{dist}/{component}/binary-{arch}/Packages`
3. Add debug logging to see what URL is being constructed
4. Handle both with and without trailing slash in base_url

**Code Changes**:
```rust
// Construct the Packages URL
let packages_url = format!(
    "{}/dists/{}/{}/binary-{}/Packages",
    base_url.trim_end_matches('/'),
    dist,
    component,
    arch
);
```

### Fix 3: GPG Key Management

**New File**: `src/gpg.rs`

**Features**:
1. Store GPG keys in `~/.config/ii/keyrings/` directory
2. Add `ii repo add --key-url <url>` flag for DEB repos
3. Download and store GPG keys
4. Verify repository signatures (optional, can be deferred)

**CLI Changes** (`src/cli.rs`):
```rust
/// GPG key URL for DEB repositories (optional)
#[arg(long, value_name = "URL")]
key_url: Option<String>,
```

**Config Changes** (`src/config.rs`):
```rust
pub struct DebRepo {
    pub url: String,
    pub dist: String,
    pub component: String,
    pub key_url: Option<String>,  // New field
}
```

**Implementation** (`src/gpg.rs`):
```rust
use std::path::PathBuf;
use crate::download::download_file;

pub fn get_keyring_dir() -> PathBuf {
    let config_dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("~/.config"));
    config_dir.join("ii").join("keyrings")
}

pub fn download_key(url: &str, name: &str) -> Result<PathBuf, IiError> {
    let keyring_dir = get_keyring_dir();
    std::fs::create_dir_all(&keyring_dir)?;

    let key_path = keyring_dir.join(format!("{}.gpg", name));
    download_file(url, &key_path)?;

    Ok(key_path)
}
```

**Usage Example**:
```bash
ii repo add deb antigravity \
  "https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev" \
  --dist antigravity-debian \
  --component main \
  --key-url https://us-central1-apt.pkg.dev/doc/repo-signing-key.gpg
```

### Fix 4: RPM XML Namespace Handling

**File**: `src/repo/rpm.rs`

**Analysis**:
- The repomd.xml file uses XML namespaces
- Previous fix added `check_end_names(false)` but may need more
- Need to properly handle namespace prefixes

**Changes**:
1. Add debug logging to see what's being parsed
2. Try multiple approaches to find the primary element:
   - With namespace: `type="primary"` in `http://linux.duke.edu/metadata/repo` namespace
   - Without namespace: `type="primary"` without namespace
   - Local name: `data` element with `type="primary"` attribute

**Code Changes**:
```rust
// Try multiple approaches to find primary
let mut primary_location = None;

// Approach 1: Check for type="primary" attribute
for attr in e.attributes().flatten() {
    let key = attr.key.into_inner();
    if key == b"type" && attr.value.as_ref() == b"primary" {
        if let Some(href) = e.attributes().find(|a| {
            a.as_ref().map(|attr| attr.key.into_inner() == b"href").unwrap_or(false)
        }) {
            primary_location = Some(href?.value.to_string());
            break;
        }
    }
}

// Approach 2: If not found, try looking for location child element
if primary_location.is_none() {
    // Parse child elements to find location
}
```

## Implementation Order

1. **Fix 1: Loading Progress** (Quick win, improves UX)
2. **Fix 2: Debian URL Construction** (Fixes immediate 404 error)
3. **Fix 4: RPM XML Parsing** (Fixes RPM repo issue)
4. **Fix 3: GPG Key Management** (More complex, can be done incrementally)

## Testing Plan

### Test 1: Loading Progress
```bash
ii cross refresh
# Expected: Progress shows 100% after all repos complete
```

### Test 2: Debian Repository
```bash
ii repo add deb antigravity \
  "https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev" \
  antigravity-debian main
ii cross refresh
# Expected: No 404 error, metadata downloaded successfully
```

### Test 3: RPM Repository
```bash
ii repo add rpm mullvad https://repository.mullvad.net/rpm/stable/x86_64/
ii cross refresh
# Expected: No XML parsing error, metadata downloaded successfully
```

### Test 4: GPG Key Management
```bash
ii repo add deb antigravity \
  "https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev" \
  antigravity-debian main \
  --key-url https://us-central1-apt.pkg.dev/doc/repo-signing-key.gpg
# Expected: Key downloaded to ~/.config/ii/keyrings/antigravity.gpg
```

## Dependencies

### New Dependencies (if needed)
- `gpgme` or similar for GPG operations (optional, can defer signature verification)
- No new dependencies needed for key download and storage

### Existing Dependencies
- `quick-xml` - XML parsing (already in use)
- `dirs` - Config directory handling (already in use)
- `reqwest` - HTTP downloads (already in use)

## Risk Assessment

### Low Risk
- Fix 1: Loading progress (UI only, no functional changes)
- Fix 2: Debian URL construction (simple string manipulation)

### Medium Risk
- Fix 4: RPM XML parsing (may need multiple iterations to get right)

### High Risk
- Fix 3: GPG key management (new feature, requires careful implementation)

## Rollback Plan

If any fix causes issues:
1. Revert the specific commit
2. Keep other fixes in place
3. Document the issue for future resolution

## Success Criteria

1. ✅ Loading progress shows 100% after all repos complete
2. ✅ Debian repository downloads metadata without 404 error
3. ✅ RPM repository downloads metadata without XML parsing error
4. ✅ GPG keys can be downloaded and stored for DEB repos
5. ✅ All three configured repos (antigravity, vscode, mullvad) refresh successfully
