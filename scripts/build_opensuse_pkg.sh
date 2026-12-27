#!/usr/bin/env bash
# ii - OpenSUSE RPM Package Builder
# Builds an OpenSUSE RPM package (.rpm) from a compiled binary

set -euo pipefail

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

    require_command rpm
    require_command rpmbuild
    require_command tar

    mkdir -p "$OUTPUT_DIR"

    VERSION=$(get_version)
    ARCH=$(get_arch)
    FILE_VERSION="${II_RELEASE_TAG:-v${VERSION}}"
    RPMDIR="$OUTPUT_DIR/rpmbuild"
    SRCDIR="$RPMDIR/SOURCES/ii-${VERSION}"
    RPMDB="$RPMDIR/.rpmdb"
    RPM_TMPDIR="$RPMDIR/tmp"
    PKGFILE="$OUTPUT_DIR/ii-${FILE_VERSION}-${ARCH}-opensuse.rpm"

    log_info "Building OpenSUSE RPM package..."
    log_info "Version: $VERSION"
    log_info "Architecture: $ARCH"
    log_info "Binary: $BINARY_PATH"

    # Clean up any previous build
    rm -rf "$RPMDIR"
    mkdir -p "$RPMDIR"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
    mkdir -p "$RPMDB" "$RPM_TMPDIR"
    rpm --dbpath "$RPMDB" --initdb >/dev/null 2>&1 || true

    # Create source directory structure
    mkdir -p "$SRCDIR/usr/bin"
    mkdir -p "$SRCDIR/usr/share/doc/packages/ii"
    mkdir -p "$SRCDIR/usr/share/licenses/ii"

    # Copy binary
    log_info "Copying binary..."
    cp "$BINARY_PATH" "$SRCDIR/usr/bin/ii"
    chmod +x "$SRCDIR/usr/bin/ii"

    # Copy license/doc files (with fallback placeholders for deterministic packaging)
    if [[ -f "$PROJECT_DIR/LICENSE" ]]; then
        cp "$PROJECT_DIR/LICENSE" "$SRCDIR/usr/share/licenses/ii/LICENSE"
    else
        log_warn "LICENSE not found; creating placeholder"
        echo "See upstream repository for license terms." > "$SRCDIR/usr/share/licenses/ii/LICENSE"
    fi

    if [[ -f "$PROJECT_DIR/README.md" ]]; then
        cp "$PROJECT_DIR/README.md" "$SRCDIR/usr/share/doc/packages/ii/README.md"
    else
        log_warn "README.md not found; creating placeholder"
        echo "ii - Install It Package Manager." > "$SRCDIR/usr/share/doc/packages/ii/README.md"
    fi

    # Create spec file
    log_info "Creating spec file..."
    cat > "$RPMDIR/SPECS/ii.spec" << EOF
%global debug_package %{nil}

Name:           ii
Version:        ${VERSION}
Release:        1
Summary: Install It - A unified package management interface for Linux

License:        GPL-3.0
URL:            https://github.com/davidson-nathan/ii
Source0:        %{name}-%{version}.tar.gz
BuildArch:      ${ARCH}

Requires:       flatpak
Requires:       libostree-1
Requires:       libglib-2_0-0

%description
ii is a universal package manager that provides a unified interface
for managing packages across multiple Linux distributions.
It supports native package management for Arch, Debian, Ubuntu,
Fedora, and OpenSUSE, as well as Flatpak packages.

%prep
%setup -q

%build
# Binary is already built

%install
rm -rf %{buildroot}
install -d %{buildroot}%{_bindir}
install -d %{buildroot}%{_docdir}/%{name}
install -d %{buildroot}%{_licensedir}/%{name}

install -m 0755 %{_builddir}/%{name}-%{version}/usr/bin/ii %{buildroot}%{_bindir}/ii
install -m 0644 %{_builddir}/%{name}-%{version}/usr/share/licenses/ii/LICENSE %{buildroot}%{_licensedir}/%{name}/LICENSE
install -m 0644 %{_builddir}/%{name}-%{version}/usr/share/doc/packages/ii/README.md %{buildroot}%{_docdir}/%{name}/README.md

%files
%{_bindir}/ii
%doc %{_docdir}/%{name}/README.md
%license %{_licensedir}/%{name}/LICENSE

%changelog
* $(date +'%a %b %d %Y') ii Contributors <https://github.com/davidson-nathan/ii> - ${VERSION}-1
- Automated release build
EOF

    # Create source tarball
    log_info "Creating source tarball..."
    tar -czf "$RPMDIR/SOURCES/ii-${VERSION}.tar.gz" -C "$RPMDIR/SOURCES" "ii-${VERSION}"

    # Build the package
    log_info "Building RPM package..."
    rpmbuild --define "_topdir $RPMDIR" \
             --define "_builddir $RPMDIR/BUILD" \
             --define "_buildrootdir $RPMDIR/BUILDROOT" \
             --define "_rpmdir $RPMDIR/RPMS" \
             --define "_srcrpmdir $RPMDIR/SRPMS" \
             --define "_specdir $RPMDIR/SPECS" \
             --define "_sourcedir $RPMDIR/SOURCES" \
             --define "_tmppath $RPM_TMPDIR" \
             --define "_dbpath $RPMDB" \
             -bb "$RPMDIR/SPECS/ii.spec"

    BUILT_RPM=$(find "$RPMDIR/RPMS" -type f -name "*.rpm" ! -name "*.src.rpm" | head -n 1 || true)

    if [[ -z "$BUILT_RPM" ]]; then
        log_error "No RPM package was produced by rpmbuild"
        exit 1
    fi

    cp "$BUILT_RPM" "$PKGFILE"

    # Clean up
    rm -rf "$RPMDIR"

    log_info "Package created successfully: $PKGFILE"
    log_info "Install with: sudo zypper install $PKGFILE"
}

main "$@"
