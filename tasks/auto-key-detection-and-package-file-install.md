# Auto Key Detection and Package File Installation Tasks

## Overview
This document outlines the tasks needed to implement automatic GPG key detection and `.deb`/`.rpm` file installation support for ii.

## Design Decisions

### Key Detection Strategy
- **`--key-url` flag**: Optional, for edge cases where auto-detection fails
- **Auto-detection**: Primary method, attempts to find keys from repo metadata
- **Fallback**: If auto-detection fails, error message suggests using `--key-url`
- **Both RPM and DEB**: Same behavior for consistency

### User Experience Goals
1. **Simple case works**: `ii repo add rpm mullvad https://repository.mullvad.net/rpm/stable/mullvad.repo`
2. **Edge cases handled**: Clear error message with `--key-url` suggestion
3. **Package file install**: `ii cross install package.deb` or `ii cross install package.rpm`

---

## Phase 1: RPM .repo File Support

### Task 1.1: Parse .repo Files
**File**: `src/repo/rpm_repo_parser.rs` (new)

**Description**: Create a parser for `.repo` file format

**.repo File Format**:
```ini
[mullvad]
name=Mullvad VPN repository
baseurl=https://repository.mullvad.net/rpm/stable/$basearch/
enabled=1
gpgcheck=1
gpgkey=https://repository.mullvad.net/rpm/mullvad-keyring.asc
```

**Implementation**:
```rust
pub struct RepoFileEntry {
    pub name: String,
    pub baseurl: String,
    pub gpgkey: Option<String>,
    pub enabled: bool,
}

pub fn parse_repo_file(content: &str) -> Result<Vec<RepoFileEntry>>;
```

**Acceptance Criteria**:
- Parse standard .repo file format
- Extract baseurl and gpgkey
- Handle multiple entries in one file
- Support variable expansion ($basearch, $releasever)

---

### Task 1.2: Auto-Detect Keys from .repo Files
**File**: `src/main.rs` (repo add command)

**Description**: When adding RPM repo with .repo URL, auto-detect and download GPG key

**Implementation**:
```rust
// In cmd_repo() function
if url.ends_with(".repo") {
    // Download and parse .repo file
    let repo_content = download_to_string(url).await?;
    let entries = parse_repo_file(&repo_content)?;

    // Extract first entry's baseurl and gpgkey
    let entry = &entries[0];
    let baseurl = entry.baseurl.clone();

    // Download GPG key if present
    if let Some(key_url) = &entry.gpgkey {
        download_key(key_url, &name)?;
    }

    // Use baseurl for the repo
    url = baseurl;
}
```

**Acceptance Criteria**:
- Detect .repo file URL
- Download and parse .repo file
- Extract baseurl and gpgkey
- Download GPG key automatically
- Fall back to manual --key-url if parsing fails

---

### Task 1.3: Auto-Detect Keys from repomd.xml
**File**: `src/repo/rpm.rs`

**Description**: Extract GPG key URL from repomd.xml if present

**repomd.xml with GPG Key**:
```xml
<repomd>
  <data type="primary">
    <location href="repodata/primary.xml.gz"/>
  </data>
  <data type="group">
    <location href="repodata/group.xml.gz"/>
  </data>
  <!-- Some repos include signatures -->
</repomd>
```

**Implementation**:
```rust
// In fetch_metadata()
// Check for repomd.xml.asc signature file
let signature_url = format!("{}/repodata/repomd.xml.asc", repo.url);
if download_exists(&signature_url).await {
    // Signature exists, key might be in standard location
    let key_url = guess_key_url(&repo.url)?;
    download_key(&key_url, &repo.name)?;
}
```

**Acceptance Criteria**:
- Check for repomd.xml.asc signature
- Try common key locations (./RPM-GPG-KEY, ./gpgkey, etc.)
- Download key if found
- Continue without error if not found (user can use --key-url)

---

## Phase 2: DEB Auto Key Detection

### Task 2.1: Parse Release/InRelease Files
**File**: `src/repo/deb.rs`

**Description**: Extract GPG key URL from Release or InRelease files

**Release File Format**:
```
Origin: Mullvad
Label: Mullvad
Suite: stable
Codename: stable
Architectures: amd64
Components: main
Description: Mullvad VPN repository

// Some repos include key location in comments
```

**Implementation**:
```rust
// In fetch_metadata()
// Try to download Release or InRelease file
let release_url = format!("{}/dists/{}/Release", base_url, dist);
if let Ok(release_content) = download_to_string(&release_url).await {
    // Check if it's signed (InRelease has signature embedded)
    if release_url.contains("InRelease") || has_signature(&release_content) {
        // Try to find key from standard locations
        let key_url = try_find_deb_key(&base_url)?;
        if let Some(key) = key_url {
            download_key(&key, &repo.name)?;
        }
    }
}
```

**Acceptance Criteria**:
- Download Release/InRelease file
- Detect if repository is signed
- Try standard key locations
- Download key if found
- Continue without error if not found

---

### Task 2.2: Try Common DEB Key Locations
**File**: `src/repo/deb.rs`

**Description**: Implement heuristic to find GPG keys in common locations

**Common Key Locations**:
- `{base_url}/repository-key.asc`
- `{base_url}/gpg-key`
- `{base_url}/archive-key.asc`
- `{base_url}/debian-key.gpg`
- `{base_url}/keyring.gpg`

**Implementation**:
```rust
fn try_find_deb_key(base_url: &str) -> Result<Option<String>> {
    let key_paths = vec![
        "repository-key.asc",
        "gpg-key",
        "archive-key.asc",
        "debian-key.gpg",
        "keyring.gpg",
    ];

    for path in key_paths {
        let key_url = format!("{}/{}", base_url, path);
        if check_url_exists(&key_url).await {
            return Ok(Some(key_url));
        }
    }

    Ok(None)
}
```

**Acceptance Criteria**:
- Try common key locations
- Return first found key URL
- Return None if none found
- Don't fail if keys not found

---

## Phase 3: .deb/.rpm File Installation

### Task 3.1: Detect .deb/.rpm Files
**File**: `src/main.rs` (cross install command)

**Description**: Detect if package argument is a local .deb or .rpm file

**Implementation**:
```rust
// In cmd_cross_install()
for package in packages {
    if package.ends_with(".deb") {
        install_deb_file(&package).await?;
    } else if package.ends_with(".rpm") {
        install_rpm_file(&package).await?;
    } else {
        // Normal package name from repo
        install_from_repo(&package).await?;
    }
}
```

**Acceptance Criteria**:
- Detect .deb and .rpm file extensions
- Route to appropriate handler
- Support both local paths and URLs

---

### Task 3.2: Extract Repo Info from .deb Files
**File**: `src/repo/deb_installer.rs` (new)

**Description**: Parse .deb control files to extract repository information

**.deb Control File**:
```
Package: mullvad-vpn
Version: 2024.1
Architecture: amd64
Maintainer: Mullvad <support@mullvad.net>
Installed-Size: 12345
Depends: libc6
Section: net
Priority: optional
Homepage: https://mullvad.net/
Description: Mullvad VPN client

// Some .debs include repo info in postinst scripts
```

**Implementation**:
```rust
pub async fn install_deb_file(package_path: &Path) -> Result<()> {
    // Extract control.tar.gz from .deb
    // Parse control file
    // Check for postinst script that adds repo
    // If found, extract repo URL and add to ii
    // Install package
}
```

**Acceptance Criteria**:
- Extract control.tar.gz from .deb
- Parse DEBIAN/control file
- Check DEBIAN/postinst for repo addition commands
- Extract repo URL if found
- Add repo to ii config
- Install package

---

### Task 3.3: Extract Repo Info from .rpm Files
**File**: `src/repo/rpm_installer.rs` (new)

**Description**: Parse .rpm files to extract repository information

**.rpm Structure**:
- Contains metadata in header
- May include scripts in postinstall
- Repo info might be in scripts

**Implementation**:
```rust
pub async fn install_rpm_file(package_path: &Path) -> Result<()> {
    // Extract .rpm header
    // Parse metadata
    // Check for postinstall script
    // Extract repo info if present
    // Add repo to ii config
    // Install package
}
```

**Acceptance Criteria**:
- Extract .rpm header
- Parse metadata
- Check for repo addition in scripts
- Extract repo URL if found
- Add repo to ii config
- Install package

---

### Task 3.4: Handle URL Downloads for .deb/.rpm Files
**File**: `src/main.rs`

**Description**: Support downloading .deb/.rpm files from URLs before installation

**Implementation**:
```rust
// In install_deb_file()
if package_path.starts_with("http://") || package_path.starts_with("https://") {
    let temp_dir = TempDir::new()?;
    let filename = Path::new(package_path).file_name().unwrap();
    let local_path = temp_dir.path().join(filename);

    download_file(package_path, &local_path).await?;
    install_deb_file(&local_path).await?;
}
```

**Acceptance Criteria**:
- Detect HTTP/HTTPS URLs
- Download to temp location
- Pass to file installer
- Clean up temp files

---

## Phase 4: Error Handling and User Guidance

### Task 4.1: Improved Error Messages
**File**: `src/error.rs`

**Description**: Add specific error types for key detection failures

**Implementation**:
```rust
#[error("Could not automatically detect GPG key for repository '{name}'.\n\n\
       To fix this, re-add the repository with the --key-url flag:\n\
       \n  ii repo add {repo_type} {name} <url> --key-url <key-url>\n\n\
       Common key locations for this repository:\n\
       - {base_url}/repository-key.asc\n\
       - {base_url}/gpg-key\n\
       - {base_url}/archive-key.asc")]
KeyDetectionFailed {
    name: String,
    repo_type: String,
    base_url: String,
}
```

**Acceptance Criteria**:
- Clear error message
- Shows exact command to fix
- Lists common key locations
- Provides helpful context

---

### Task 4.2: Warning for Unsigned Repos
**File**: `src/main.rs`

**Description**: Warn user when adding unsigned repository

**Implementation**:
```rust
if auto_detect_key_failed && key_url.is_none() {
    println!("⚠️  Warning: Could not find GPG key for this repository.");
    println!("   The repository will be added, but package signatures will not be verified.");
    println!("   This is a security risk. To fix this, re-add with --key-url:");
    println!("   \n  ii repo add {} {} <url> --key-url <key-url>\n", repo_type, name);

    // Ask for confirmation
    if !confirm("Continue anyway?") {
        return Err(IiError::AbortedByUser);
    }
}
```

**Acceptance Criteria**:
- Warning message displayed
- Security risk explained
- Fix instructions provided
- User confirmation required
- Can be bypassed with --yes flag

---

### Task 4.3: Verbose Mode for Debugging
**File**: `src/main.rs`

**Description**: Add detailed logging for key detection process

**Implementation**:
```rust
if verbose {
    println!("Attempting to detect GPG key from repository metadata...");
    println!("  Trying: .repo file parsing");
    println!("  Trying: repomd.xml signature check");
    println!("  Trying: common key locations");
    println!("  Result: {}", result);
}
```

**Acceptance Criteria**:
- Shows all attempted methods
- Displays URLs tried
- Shows success/failure for each
- Only shown with --verbose flag

---

## Phase 5: Testing and Documentation

### Task 5.1: Unit Tests for Key Detection
**File**: `tests/unit/test_key_detection.rs` (new)

**Test Cases**:
- Parse .repo file with gpgkey
- Parse .repo file without gpgkey
- Parse .repo file with multiple entries
- Detect key from Release file
- Detect key from InRelease file
- Try common key locations
- Handle missing keys gracefully

---

### Task 5.2: Integration Tests
**File**: `tests/integration/test_repo_add.rs`

**Test Cases**:
- Add RPM repo with .repo file (auto-detect key)
- Add RPM repo with --key-url (manual key)
- Add DEB repo (auto-detect key)
- Add DEB repo with --key-url (manual key)
- Add unsigned repo (show warning)
- Install .deb file with repo
- Install .rpm file with repo

---

### Task 5.3: Update Documentation
**File**: `docs/commands.md`

**Add Sections**:
- Automatic GPG key detection
- Using --key-url for manual specification
- Installing .deb/.rpm files
- Troubleshooting key detection issues

---

## Implementation Order

### Priority 1 (Core Functionality)
1. Task 1.1: Parse .repo files
2. Task 1.2: Auto-detect keys from .repo files
3. Task 2.1: Parse Release/InRelease files
4. Task 4.1: Improved error messages
5. Task 4.2: Warning for unsigned repos

### Priority 2 (Enhanced Detection)
6. Task 1.3: Auto-detect keys from repomd.xml
7. Task 2.2: Try common DEB key locations
8. Task 4.3: Verbose mode for debugging

### Priority 3 (Package File Support)
9. Task 3.1: Detect .deb/.rpm files
10. Task 3.2: Extract repo info from .deb files
11. Task 3.3: Extract repo info from .rpm files
12. Task 3.4: Handle URL downloads

### Priority 4 (Testing & Docs)
13. Task 5.1: Unit tests
14. Task 5.2: Integration tests
15. Task 5.3: Update documentation

---

## Feasibility Analysis

### ✅ Fully Feasible
- **Parse .repo files**: Standard INI format, well-documented
- **Auto-detect RPM keys**: .repo files have gpgkey field
- **Auto-detect DEB keys**: Common key locations are predictable
- **Error handling**: Straightforward implementation

### ⚠️ Partially Feasible
- **Extract repo from .deb files**:
  - **Feasible**: Parse control file
  - **Not Feasible**: Repo info might not be in .deb (only in postinst script)
  - **Best Solution**: Parse postinst script for repo addition commands (sed/grep patterns)

- **Extract repo from .rpm files**:
  - **Feasible**: Extract header metadata
  - **Not Feasible**: Repo info might not be in .rpm (only in scripts)
  - **Best Solution**: Parse scriptlet for repo addition commands (regex patterns)

### ❌ Not Feasible
- **100% automatic repo extraction**: Some packages don't include repo info
  - **Workaround**: Show error message asking user to add repo manually

---

## Summary

**Total Tasks**: 15
**Estimated Effort**: 3-4 days
**Risk Level**: Medium (package file extraction is complex)

**Recommended Approach**:
1. Start with Priority 1 (core auto-detection)
2. Test with real repositories (Mullvad, Google, etc.)
3. Implement Priority 2 (enhanced detection)
4. Implement Priority 3 (package files) if needed
5. Always provide fallback to manual --key-url

**Success Criteria**:
- `ii repo add rpm mullvad https://...mullvad.repo` works without --key-url
- `ii repo add deb mullvad https://...` works without --key-url (when key is discoverable)
- Clear error messages when auto-detection fails
- `ii cross install package.deb` extracts and adds repo automatically
