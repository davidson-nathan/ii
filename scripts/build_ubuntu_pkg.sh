#!/usr/bin/env bash
# ii - Ubuntu Package Builder
# Builds an Ubuntu package (.deb) from a compiled binary

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

log_info() {
    echo -e "${GREEN}[ubuntu-pkg]${NC} $1" >&2
}

log_error() {
    echo -e "${RED}[ubuntu-pkg]${NC} $1" >&2
}

log_warn() {
    echo -e "${YELLOW}[ubuntu-pkg]${NC} $1" >&2
}

# Extract version from Cargo.toml
get_version() {
    grep '^version = ' "$PROJECT_DIR/Cargo.toml" | sed 's/version = "\(.*\)"/\1/'
}

# Get architecture
get_arch() {
    case "$(uname -m)" in
        x86_64) echo "amd64" ;;
        aarch64) echo "arm64" ;;
        armv7l) echo "armhf" ;;
        i386|i686) echo "i386" ;;
        *) echo "amd64" ;;
    esac
}

main() {
    BINARY_PATH="${1:-$PROJECT_DIR/target/release/ii}"
    OUTPUT_DIR="${2:-$PROJECT_DIR/target/release}"

    if [[ ! -f "$BINARY_PATH" ]]; then
        log_error "Binary not found at: $BINARY_PATH"
        log_error "Please build the binary first with: cargo build --release"
        exit 1
    fi

    VERSION=$(get_version)
    ARCH=$(get_arch)
    FILE_VERSION="${II_RELEASE_TAG:-v${VERSION}}"
    PKGDIR="$OUTPUT_DIR/ubuntu-pkg"
    PKGFILE="$OUTPUT_DIR/ii-${FILE_VERSION}-${ARCH}-ubuntu.deb"

    log_info "Building Ubuntu package..."
    log_info "Version: $VERSION"
    log_info "Architecture: $ARCH"
    log_info "Binary: $BINARY_PATH"

    # Clean up any previous build
    rm -rf "$PKGDIR"
    mkdir -p "$PKGDIR"

    # Create Ubuntu package directory structure
    log_info "Creating package directory structure..."
    mkdir -p "$PKGDIR/DEBIAN"
    mkdir -p "$PKGDIR/usr/bin"
    mkdir -p "$PKGDIR/usr/share/doc/ii"
    mkdir -p "$PKGDIR/usr/share/licenses/ii"
    mkdir -p "$PKGDIR/usr/share/man/man1"

    # Copy binary
    log_info "Copying binary..."
    cp "$BINARY_PATH" "$PKGDIR/usr/bin/ii"
    chmod +x "$PKGDIR/usr/bin/ii"

    # Copy license
    if [[ -f "$PROJECT_DIR/LICENSE" ]]; then
        cp "$PROJECT_DIR/LICENSE" "$PKGDIR/usr/share/licenses/ii/"
    fi

    # Copy documentation
    if [[ -f "$PROJECT_DIR/README.md" ]]; then
        cp "$PROJECT_DIR/README.md" "$PKGDIR/usr/share/doc/ii/"
    fi

    # Create control file
    log_info "Creating control file..."
    cat > "$PKGDIR/DEBIAN/control" << EOF
Package: ii
Version: ${VERSION}~ubuntu1
Architecture: ${ARCH}
Maintainer: ii Contributors <https://github.com/davidson-nathan/ii>
Installed-Size: $(du -sk "$PKGDIR" | cut -f1)
Depends: libc6, libflatpak1, libostree-1-0, libglib2.0-0
Section: utils
Priority: optional
Homepage: https://github.com/davidson-nathan/ii
Description: Install It - A unified package management interface for Linux
 ii is a universal package manager that provides a unified interface
 for managing packages across multiple Linux distributions.
 It supports native package management for Arch, Debian, Ubuntu,
 Fedora, and OpenSUSE, as well as Flatpak packages.
 .
 This package is built specifically for Ubuntu.
EOF

    # Create conffiles (empty for now)
    touch "$PKGDIR/DEBIAN/conffiles"

    # Create changelog
    cat > "$PKGDIR/usr/share/doc/ii/changelog" << EOF
ii (${VERSION}~ubuntu1) unstable; urgency=medium

  * Initial Ubuntu release
  * Universal package manager supporting multiple distributions
  * Flatpak integration included

 -- ii Contributors <https://github.com/davidson-nathan/ii>  $(date -R)
EOF

    gzip -9 "$PKGDIR/usr/share/doc/ii/changelog"

    # Create md5sums
    log_info "Creating md5sums..."
    find "$PKGDIR" -type f ! -path "$PKGDIR/DEBIAN/*" -exec md5sum {} \; | \
        sed "s|$PKGDIR/||" | sed 's|^\./||' > "$PKGDIR/DEBIAN/md5sums"

    # Set proper permissions
    find "$PKGDIR" -type d -exec chmod 0755 {} \;
    find "$PKGDIR/DEBIAN" -type f -exec chmod 0644 {} \;
    chmod 0755 "$PKGDIR/usr/bin/ii"

    # Calculate installed size
    INSTALLED_SIZE=$(du -sk "$PKGDIR" | cut -f1)
    sed -i "s/Installed-Size:.*/Installed-Size: $INSTALLED_SIZE/" "$PKGDIR/DEBIAN/control"

    # Build the package. Prefer root-style ownership metadata when supported.
    log_info "Building package..."
    if dpkg-deb --help 2>&1 | grep -q -- '--root-owner-group'; then
        dpkg-deb --root-owner-group --build "$PKGDIR" "$PKGFILE"
    else
        dpkg-deb --build "$PKGDIR" "$PKGFILE"
    fi

    # Clean up
    rm -rf "$PKGDIR"

    log_info "Package created successfully: $PKGFILE"
    log_info "Install with: sudo dpkg -i $PKGFILE"
}

main "$@"
