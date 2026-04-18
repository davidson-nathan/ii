#!/bin/bash
# ii - Arch Linux Package Builder
# Builds an Arch Linux package (.zst) from a compiled binary

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

log_info() {
    echo -e "${GREEN}[arch-pkg]${NC} $1" >&2
}

log_error() {
    echo -e "${RED}[arch-pkg]${NC} $1" >&2
}

log_warn() {
    echo -e "${YELLOW}[arch-pkg]${NC} $1" >&2
}

# Extract version from Cargo.toml
get_version() {
    grep '^version = ' "$PROJECT_DIR/Cargo.toml" | sed 's/version = "\(.*\)"/\1/'
}

# Get architecture
get_arch() {
    case "$(uname -m)" in
        x86_64) echo "x86_64" ;;
        aarch64) echo "aarch64" ;;
        armv7h) echo "armv7h" ;;
        *) echo "any" ;;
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
    PKGDIR="$OUTPUT_DIR/arch-pkg"
    PKGFILE="$OUTPUT_DIR/ii-v${VERSION}-${ARCH}-arch.pkg.tar.zst"

    log_info "Building Arch Linux package..."
    log_info "Version: $VERSION"
    log_info "Architecture: $ARCH"
    log_info "Binary: $BINARY_PATH"

    # Clean up any previous build
    rm -rf "$PKGDIR"
    mkdir -p "$PKGDIR"

    # Create package directory structure
    mkdir -p "$PKGDIR/usr/bin"
    mkdir -p "$PKGDIR/usr/share/licenses/ii"
    mkdir -p "$PKGDIR/usr/share/doc/ii"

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

    # Create .PKGINFO
    log_info "Creating .PKGINFO..."
    cat > "$PKGDIR/.PKGINFO" << EOF
pkgname = ii
pkgbase = ii
pkgver = ${VERSION}-1
pkgdesc = Install It - Universal Package Manager
url = https://github.com/nathansandev/ii
builddate = $(date +%s)
packager = ii CI
size = $(stat -f%z "$BINARY_PATH" 2>/dev/null || stat -c%s "$BINARY_PATH")
arch = ${ARCH}
license = GPL3
depend = alpm
depend = flatpak
provides = ii
conflicts = ii-git

EOF

    # Create .MTREE
    log_info "Creating .MTREE..."
    cd "$PKGDIR"
    bsdtar -czf .MTREE --format=mtree \
        --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' \
        usr

    # Create package
    log_info "Creating package archive..."
    cd "$PKGDIR"
    bsdtar -czf "$PKGFILE" --format=mtree \
        --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' \
        .PKGINFO .MTREE usr

    # Clean up
    cd "$PROJECT_DIR"
    rm -rf "$PKGDIR"

    log_info "Package created successfully: $PKGFILE"
    log_info "Install with: sudo pacman -U $PKGFILE"
}

main "$@"
