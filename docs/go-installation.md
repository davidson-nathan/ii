# Go Installation with ii

This document describes how to install, update, and manage multiple versions of Go using the `ii` package manager.

## Overview

`ii` provides secure tarball installation for development tools like Go, with:

- **SHA256 checksum verification** - Every download is verified
- **Multiple version support** - Install Go 1.21, 1.22, 1.23 simultaneously
- **Slot system** - Easy switching between versions
- **Atomic operations** - Failed installs are automatically rolled back

---

## Quick Start

### Install Latest Go

```bash
ii tar install go
```

### Install Specific Version

```bash
ii tar install go --version 1.22.5
```

### Install Multiple Versions

```bash
ii tar install go --version 1.21.0 --slot 1.21
ii tar install go --version 1.22.5 --slot 1.22
ii tar install go --version 1.23.0 --slot 1.23
```

---

## Security Verification

`ii` automatically performs security verification for all Go installations:

### 1. Download Verification

```
ii tar install go --version 1.22.5

:: Downloading Go 1.22.5...
:: URL: https://go.dev/dl/go1.22.5.linux-amd64.tar.gz
:: Downloading checksum from go.dev...
:: Checksum: b49fda1ca29a1946d6bb2a5a6982cf07ccd2aba849289508ee0f9918f6bb4552
:: Verifying SHA256...
:: Checksum verified ✓
:: Installing...
```

### 2. Manual Verification

You can provide your own checksum:

```bash
ii tar install https://go.dev/dl/go1.22.5.linux-amd64.tar.gz \
    --checksum b49fda1ca29a1946d6bb2a5a6982cf07ccd2aba849289508ee0f9918f6bb4552
```

### 3. Checksum File

Or use the official checksum file:

```bash
ii tar install https://go.dev/dl/go1.22.5.linux-amd64.tar.gz \
    --checksum-file https://go.dev/dl/go1.22.5.linux-amd64.tar.gz.sha256
```

---

## Managing Multiple Versions

### List Installed Versions

```bash
ii tar list go
```

Output:
```
NAME    VERSION   SLOT    PATH                    DEFAULT    BINARIES
go      1.21.0    1.21    /usr/local/go-1.21      no         go, gofmt
go      1.22.5    1.22    /usr/local/go-1.22      yes        go, gofmt
go      1.23.0    1.23    /usr/local/go-1.23      no         go, gofmt
```

### Run Specific Version

```bash
# Run default version
ii tar run go version
# go version go1.22.5 linux/amd64

# Run specific slot
ii tar run go@1.21 version
# go version go1.21.0 linux/amd64

# Build with specific version
ii tar run go@1.23 build -o app main.go
```

### Switch Default Version

```bash
ii tar default go 1.23
```

### Remove a Version

```bash
ii tar remove go --slot 1.21
```

---

## Updating Go

### Update to Latest

```bash
ii tar update go
```

### Update Specific Slot

```bash
ii tar update go --slot 1.22
```

### Check for Updates

```bash
ii tar check go
# Go 1.22.5 -> 1.22.6 available
```

---

## Complete Workflow Example

### Setting Up a Development Environment

```bash
# 1. Install Go versions for testing
ii tar install go --version 1.21.0 --slot 1.21
ii tar install go --version 1.22.5 --slot 1.22
ii tar install go --version 1.23.0 --slot 1.23

# 2. Set 1.22 as default (LTS)
ii tar default go 1.22

# 3. Verify installation
ii tar list go

# 4. Test with different versions
ii tar run go@1.21 test ./...
ii tar run go@1.22 test ./...
ii tar run go@1.23 test ./...

# 5. Build release with stable version
ii tar run go@1.22 build -o myapp
```

---

## How ii Handles Go Installation

### Automatic Steps

When you run `ii tar install go --version 1.22.5`:

1. **Registry Lookup**
   - Download URL: `https://go.dev/dl/go1.22.5.linux-amd64.tar.gz`
   - Checksum URL: `https://go.dev/dl/go1.22.5.linux-amd64.tar.gz.sha256`

2. **Secure Download**
   - HTTPS enforced
   - Certificate validated
   - Progress displayed

3. **Checksum Verification**
   - Download official SHA256 checksum
   - Compute SHA256 of downloaded tarball
   - Compare values
   - Abort on mismatch

4. **Atomic Installation**
   - Extract to temporary directory
   - Verify extraction
   - Atomic move to `/usr/local/go-{slot}`
   - Create symlinks in `/usr/local/bin`

5. **Database Recording**
   - Save installation metadata
   - Record checksum for audit
   - Enable rollback

### Directory Structure

After installation:

```
/usr/local/
├── go-1.22/              # Go installation
│   ├── bin/
│   │   ├── go
│   │   ├── gofmt
│   │   └── ...
│   ├── src/
│   └── ...
└── go -> go-1.22/        # Symlink to default

/usr/local/bin/
├── go -> ../go/bin/go
├── go-1.22 -> ../go-1.22/bin/go
└── gofmt -> ../go/bin/gofmt
```

---

## Comparison with Manual Installation

### Manual Method (Traditional)

```bash
# 1. Download
wget https://go.dev/dl/go1.22.5.linux-amd64.tar.gz

# 2. Verify (manual)
sha256sum go1.22.5.linux-amd64.tar.gz
# Compare with website manually

# 3. Remove old version
sudo rm -rf /usr/local/go

# 4. Install
sudo tar -C /usr/local -xzf go1.22.5.linux-amd64.tar.gz

# 5. Configure PATH (manual)
echo 'export PATH=$PATH:/usr/local/go/bin' >> ~/.bashrc
source ~/.bashrc

# 6. Verify
go version
```

### ii Method (Automated)

```bash
# All steps in one command
ii tar install go --version 1.22.5

# Automatic:
# - Download
# - SHA256 verification
# - Installation
# - PATH configuration
# - Database tracking
```

---

## Troubleshooting

### Checksum Mismatch

If verification fails:

```
:: ERROR: Checksum mismatch!
:: Expected: b49fda1ca29a1946d6bb2a5a6982cf07ccd2aba849289508ee0f9918f6bb4552
:: Got:      different_hash_value
:: Download may be corrupted or tampered.
:: File deleted. Please try again.
```

**Solution:** Re-run the install command. If it persists, check your network or report the issue.

### Permission Denied

If you get permission errors:

```bash
# Run with sudo for system-wide install
sudo ii tar install go --version 1.22.5

# Or install to user directory
ii tar install go --version 1.22.5 --path ~/.local
```

### Version Not Found

If a version is not available:

```
:: ERROR: Go version 1.99.0 not found
:: Available versions: 1.21.0, 1.22.5, 1.23.0
```

**Solution:** Use a valid version from the list.

---

## Environment Variables

When running Go via `ii tar run`, these variables are set:

```bash
II_TAR_PACKAGE=go
II_TAR_SLOT=1.22
II_TAR_VERSION=1.22.5
II_TAR_PATH=/usr/local/go-1.22
```

This allows Go tools to detect they were launched via `ii`.

---

## See Also

- [Tar Installation Guide](./tar-installation.md) - General tarball installation
- [Slot System](./slot-system.md) - Managing multiple versions
- [Security Verification](./security-verification.md) - How ii verifies downloads
