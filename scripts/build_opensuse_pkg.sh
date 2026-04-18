#!/bin/bash
# ii - OpenSUSE RPM Package Builder
# Builds an OpenSUSE RPM package (.rpm) from a compiled binary

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

log_info() {
    echo -e "${GREEN}[opensuse-rpm]${NC} $1" >&2
}

log_error() {
    echo -e "${RED}[opensuse-rpm]${NC} $1" >&2
}

log_warn() {
    echo -e "${YELLOW}[opensuse-rpm]${NC} $1" >&2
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
        armv7hl) echo "armv7hl" ;;
        i386|i686) echo "i586" ;;
        *) echo "x86_64" ;;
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
    RPMDIR="$OUTPUT_DIR/rpmbuild"
    PKGFILE="$OUTPUT_DIR/ii-v${VERSION}-${ARCH}-opensuse.rpm"

    log_info "Building OpenSUSE RPM package..."
    log_info "Version: $VERSION"
    log_info "Architecture: $ARCH"
    log_info "Binary: $BINARY_PATH"

    # Clean up any previous build
    rm -rf "$RPMDIR"
    mkdir -p "$RPMDIR"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

    # Create source directory structure
    mkdir -p "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/bin"
    mkdir -p "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/share/doc/packages/ii"
    mkdir -p "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/share/licenses/ii"
    mkdir -p "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/share/man/man1"

    # Copy binary
    log_info "Copying binary..."
    cp "$BINARY_PATH" "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/bin/ii"
    chmod +x "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/bin/ii"

    # Copy license
    if [[ -f "$PROJECT_DIR/LICENSE" ]]; then
        cp "$PROJECT_DIR/LICENSE" "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/share/licenses/ii/"
    fi

    # Copy documentation
    if [[ -f "$PROJECT_DIR/README.md" ]]; then
        cp "$PROJECT_DIR/README.md" "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr/share/doc/packages/ii/"
    fi

    # Create spec file
    log_info "Creating spec file..."
    cat > "$RPMDIR/SPECS/ii.spec" << EOF
Name:           ii
Version:        ${VERSION}
Release:        1
Summary:        Install It - Universal Package Manager

License:        GPL-3.0
URL:            https://github.com/nathansandev/ii
Source0:        %{name}-%{version}.tar.gz

Requires:       flatpak
Requires:       libostree-1
Requires:       libglib-2_0-0

%description
ii is a universal package manager that provides a unified interface
for managing packages across multiple Linux distributions.
It supports native package management for Arch, Debian, Ubuntu,
Fedora, and OpenSUSE, as well as Flatpak packages.

%prep
%setup -q -T -b 0

%build
# Binary is already built

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}/usr/bin
mkdir -p %{buildroot}/usr/share/doc/packages/ii
mkdir -p %{buildroot}/usr/share/licenses/ii

install -m 0755 %{_builddir}/%{name}-%{version}/usr/bin/ii %{buildroot}/usr/bin/ii
install -m 0644 %{_builddir}/%{name}-%{version}/usr/share/licenses/ii/LICENSE %{buildroot}/usr/share/licenses/ii/ 2>/dev/null || true
install -m 0644 %{_builddir}/%{name}-%{version}/usr/share/doc/packages/ii/README.md %{buildroot}/usr/share/doc/packages/ii/ 2>/dev/null || true

%files
%defattr(-,root,root,-)
%doc /usr/share/doc/packages/ii
%license /usr/share/licenses/ii
%{_bindir}/ii

%changelog
* $(date +'%a %b %d %Y') ii Contributors <https://github.com/nathansandev/ii>
- Initial OpenSUSE release
- Universal package manager supporting multiple distributions
- Flatpak integration included
EOF

    # Create source tar
    log_info "Creating source tarball..."
    mkdir -p "$RPMDIR/BUILD/ii-${VERSION}"
    cp -r "$RPMDIR/BUILDROOT/ii-${VERSION}-1.${ARCH}/usr" "$RPMDIR/BUILD/ii-${VERSION}/"
    tar czf "$RPMDIR/SOURCES/ii-${VERSION}.tar.gz" -C "$RPMDIR/BUILD" "ii-${VERSION}"

    # Build the package
    log_info "Building RPM package..."
    rpmbuild --define "_topdir $RPMDIR" \
             --define "_builddir $RPMDIR/BUILD" \
             --define "_buildrootdir $RPMDIR/BUILDROOT" \
             --define "_rpmdir $RPMDIR/RPMS" \
             --define "_srcrpmdir $RPMDIR/SRPMS" \
             --define "_specdir $RPMDIR/SPECS" \
             --define "_sourcedir $RPMDIR/SOURCES" \
             -bb "$RPMDIR/SPECS/ii.spec"

    # Find the built package
    find "$RPMDIR/RPMS" -name "*.rpm" -exec cp {} "$OUTPUT_DIR/" \;

    # Rename to have better name
    if ls "$OUTPUT_DIR"/ii-${VERSION}-1.*.rpm 1> /dev/null 2>&1; then
        mv "$OUTPUT_DIR"/ii-${VERSION}-1.*.rpm "$PKGFILE" 2>/dev/null || true
    fi

    # Clean up
    rm -rf "$RPMDIR"

    if [[ -f "$PKGFILE" ]]; then
        log_info "Package created successfully: $PKGFILE"
        log_info "Install with: sudo zypper install $PKGFILE"
    else
        log_warn "Package may have been created with a different name in: $OUTPUT_DIR"
    fi
}

main "$@"
