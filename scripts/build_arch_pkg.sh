#!/usr/bin/env bash
# ii - Arch Linux Package Builder
# Builds an Arch Linux package (.zst) from a compiled binary

set -euo pipefail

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

require_command() {
    local cmd="$1"
    if ! command -v "$cmd" >/dev/null 2>&1; then
        log_error "Required command not found: $cmd"
        exit 1
    fi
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

    require_command bsdtar
    require_command gzip
    require_command zstd

    mkdir -p "$OUTPUT_DIR"

    VERSION=$(get_version)
    ARCH=$(get_arch)
    BIN_SIZE=$(stat -f%z "$BINARY_PATH" 2>/dev/null || stat -c%s "$BINARY_PATH")
    FILE_VERSION="${II_RELEASE_TAG:-v${VERSION}}"
    PKGDIR="$OUTPUT_DIR/arch-pkg"
    PKGFILE="$OUTPUT_DIR/ii-${FILE_VERSION}-${ARCH}-arch.pkg.tar.zst"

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
    else
        log_warn "LICENSE not found; creating placeholder"
        echo "See upstream repository for license terms." > "$PKGDIR/usr/share/licenses/ii/LICENSE"
    fi

    # Copy documentation
    if [[ -f "$PROJECT_DIR/README.md" ]]; then
        cp "$PROJECT_DIR/README.md" "$PKGDIR/usr/share/doc/ii/"
    else
        log_warn "README.md not found; creating placeholder"
        echo "ii - Install It Package Manager." > "$PKGDIR/usr/share/doc/ii/README.md"
    fi

    # Create .PKGINFO
    log_info "Creating .PKGINFO..."
    cat > "$PKGDIR/.PKGINFO" << EOF
pkgname = ii
pkgbase = ii
pkgver = ${VERSION}-1
pkgdesc = Install It - A unified package management interface for Linux
url = https://github.com/davidson-nathan/ii
builddate = $(date +%s)
packager = ii CI
size = ${BIN_SIZE}
arch = ${ARCH}
license = GPL3
depend = alpm
depend = flatpak
provides = ii
conflicts = ii-git

EOF

    # Create compressed .MTREE
    log_info "Creating .MTREE..."
    bsdtar --format=mtree \
        --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' \
        -cf - -C "$PKGDIR" usr | gzip -n -c > "$PKGDIR/.MTREE"

    # Create package archive as tar.zst (portable across bsdtar variants)
    log_info "Creating package archive..."
    bsdtar -cf - -C "$PKGDIR" .PKGINFO .MTREE usr | zstd -q -T0 -z -o "$PKGFILE"

    # Clean up
    rm -rf "$PKGDIR"

    log_info "Package created successfully: $PKGFILE"
    log_info "Install with: sudo pacman -U $PKGFILE"
}

main "$@"
