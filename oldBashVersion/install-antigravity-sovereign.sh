#!/bin/bash
# Sovereign Install Script for Antigravity (Auto-Discovery)
# BYPASSES AUR. Uses Official Google Source Metadata.

REPO_ROOT="https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev"
# Standard Debian Repo Layout for 'main' component, amd64 architecture
# Standard Debian Repo Layout for 'main' component, amd64 architecture
# Note: We probe for both Packages (plaintext) and Packages.gz (compressed) below.

echo ">>> [1/7] Fetching official metadata from Google Artifact Registry..."

# Try fetching plaintext Packages file first (common in Artifact Registry)
METADATA_URL_PLAIN="${REPO_ROOT}/dists/antigravity-debian/main/binary-amd64/Packages"
METADATA_URL_GZ="${REPO_ROOT}/dists/antigravity-debian/main/binary-amd64/Packages.gz"

# Attempt 1: Plaintext
METADATA=$(curl -sL "$METADATA_URL_PLAIN")

# Check if we got valid metadata (look for generic Package: header)
if [[ "$METADATA" != *"Package: "* ]]; then
    echo "    Plaintext metadata not found or invalid. Trying gzip..."
    
    # Attempt 2: Gzip
    METADATA_GZ=$(curl -sL "$METADATA_URL_GZ")
    
    # Check if we got an error message (XML) instead of binary
    if [[ "$METADATA_GZ" == *"Error"* ]] || [[ "$METADATA_GZ" == *"Not Found"* ]]; then
        echo "!!! Error: Metadata verify failed."
        echo "Debug Response: $METADATA_GZ"
        exit 1
    fi
    
    # Try to unzip
    METADATA=$(echo "$METADATA_GZ" | gunzip 2>/dev/null)
fi

if [[ "$METADATA" != *"Package: antigravity"* ]]; then
    echo "!!! Error: Could not retrieve valid package list from Google."
    echo "URLs attempted:"
    echo "1. $METADATA_URL_PLAIN"
    echo "2. $METADATA_URL_GZ"
    echo "Server Response Snippet:"
    echo "${METADATA:0:200}" # Print first 200 chars for debug
    exit 1
fi

echo ">>> [2/7] Parsing latest version info..."
# Parse the stanza for 'Package: antigravity'
# We grab the Filename and SHA256 fields relative to that package block.
# Note: This simple grep relies on the standard ordering in Packages files.
REL_PATH=$(echo "$METADATA" | grep -A 20 "Package: antigravity" | grep "Filename:" | head -n 1 | awk '{print $2}')
EXPECTED_SHA=$(echo "$METADATA" | grep -A 20 "Package: antigravity" | grep "SHA256:" | head -n 1 | awk '{print $2}')
VERSION_STRING=$(echo "$METADATA" | grep -A 20 "Package: antigravity" | grep "Version:" | head -n 1 | awk '{print $2}')

if [ -z "$REL_PATH" ] || [ -z "$EXPECTED_SHA" ]; then
    echo "!!! Error: Could not parse Filename or SHA256 from metadata."
    echo "Debug: Metadata dump head:"
    echo "$METADATA" | head -n 20
    exit 1
fi

FULL_URL="${REPO_ROOT}/${REL_PATH}"

echo "    Target Version: $VERSION_STRING"
echo "    URL:            $FULL_URL"
echo "    Expected SHA:   $EXPECTED_SHA"

# Download contents to a temporary build directory
TIMESTAMP=$(date +%s)
BUILD_DIR="/tmp/antigravity-build-$TIMESTAMP"
mkdir -p "$BUILD_DIR"

echo ">>> [3/7] Downloading binary..."
echo "    Destination: $BUILD_DIR/antigravity.deb"
wget -q --show-progress -O "$BUILD_DIR/antigravity.deb" "$FULL_URL"

echo ">>> [4/7] Verifying Integrity..."
COMPUTED_SHA=$(sha256sum "$BUILD_DIR/antigravity.deb" | awk '{print $1}')

if [ "$COMPUTED_SHA" != "$EXPECTED_SHA" ]; then
    echo "!!! CRITICAL SECURITY FAILURE !!!"
    echo "The downloaded file does NOT match the official repository hash."
    echo "Expected: $EXPECTED_SHA"
    echo "Computed: $COMPUTED_SHA"
    echo "Potential Man-in-the-Middle or Corruption. Aborting."
    rm -rf "$BUILD_DIR"
    exit 1
else
    echo "    Hash Verified. Supply chain clean."
fi

echo ">>> [5/7] Generating Arch Linux PKGBUILD..."

# Convert Debian version to Arch compatible (replace dashes with underscores)
PKGVER_ARCH="${VERSION_STRING//-/_}"

cat <<EOF > "$BUILD_DIR/PKGBUILD"
# Maintainer: Sovereign Antigravity Script <$(whoami)@local>
pkgname=antigravity-sovereign-bin
pkgver=${PKGVER_ARCH}
pkgrel=1
pkgdesc="Antigravity Agentic IDE (Sovereign Install via Google Source)"
arch=('x86_64')
url="${REPO_ROOT}"
license=('Proprietary')
options=('!strip' '!debug')
provides=('antigravity')
conflicts=('antigravity' 'antigravity-bin')
depends=('alsa-lib' 'gtk3' 'nss' 'libxss')
source=("antigravity.deb::file://${BUILD_DIR}/antigravity.deb")
sha256sums=('${COMPUTED_SHA}')

package() {
    cd "\$srcdir"
    
    # Deb files contain 'data.tar.xz' which holds the file system
    # makepkg handles extracting the deb into srcdir, so data.tar.xz is here
    bsdtar -xf data.tar.xz

    # Prepare directories
    install -d "\$pkgdir/opt/antigravity"
    install -d "\$pkgdir/usr/bin"
    install -d "\$pkgdir/usr/share/applications"

    # Extract/Copy Main Application Files
    # The structure inside data.tar.xz is usually ./usr/share/antigravity/
    if [ -d "usr/share/antigravity" ]; then
        cp -r usr/share/antigravity/* "\$pkgdir/opt/antigravity/"
    else
        echo "Error: Unexpected directory structure in deb."
        exit 1
    fi

    # Create /usr/bin Symlink
    ln -s /opt/antigravity/antigravity "\$pkgdir/usr/bin/antigravity"

    # Create Desktop Entry
    cat <<DESKTOP > "\$pkgdir/usr/share/applications/antigravity-sovereign.desktop"
[Desktop Entry]
Name=Antigravity (Sovereign)
Comment=Agentic IDE (Verified Install)
Exec=/opt/antigravity/antigravity %F
Icon=antigravity
Type=Application
StartupNotify=true
Categories=Development;IDE;
MimeType=text/plain;inode/directory;
DESKTOP

    # Permissions
    chmod +x "\$pkgdir/opt/antigravity/antigravity"
}
EOF

echo ">>> [6/7] Building and Installing Package (makepkg)..."
cd "$BUILD_DIR"

# -s: sync deps, -i: install, -c: clean, --noconfirm: non-interactive
if makepkg -si --noconfirm; then
    echo ">>> [7/7] Installation Successful."
    echo ">>> Cleaning up..."
    cd ..
    rm -rf "$BUILD_DIR"
    echo ">>> SUCCESS. Antigravity checked, built, and installed via Pacman."
else
    echo "!!! Error: makepkg failed."
    # Leave build dir for inspection
    echo "Debug: Build directory left at $BUILD_DIR"
    exit 1
fi
