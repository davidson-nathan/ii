#!/usr/bin/env bash
set -euo pipefail

# === CONFIGURATION ===
REPO_URL="https://repository.mullvad.net/rpm/stable/x86_64/"
PKGNAME="mullvadvpn"
TMP_DIR="$(mktemp -d)"
ARCH="x86_64"
VERSION_FILE="$HOME/.${PKGNAME}_last_version"

# === DOWNLOAD FLAGS (as requested) ===
CURL_FLAGS="--progress-bar -fL" # Default: Show progress bar
for arg in "$@"; do
    case "$arg" in
        --quiet)
            CURL_FLAGS="-fL -sS" # Silent but show errors
            ;;
        --verbose)
            CURL_FLAGS="-fL" # Full output
            ;;
    esac
done

# Cleanup on exit
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

# === FUNCTIONS ===

get_next_version() {
    local today
    today=$(date +%Y.%-m.%-d) # e.g., 2025.8.14
    local revision=1

    if [[ -f "$VERSION_FILE" ]]; then
        local last_version
        last_version=$(<"$VERSION_FILE")
        local last_date="${last_version%.*}"
        local last_revision="${last_version##*.}"

        if [[ "$last_date" == "$today" ]]; then
            revision=$((last_revision + 1))
        fi
    fi
    echo "${today}.${revision}"
}

create_pkgbuild() {
    local version="$1"
    local rpm_filename="$2"

    cat > "$TMP_DIR/PKGBUILD" <<EOF
# Maintainer: T3 Chat
pkgname="$PKGNAME"
_pkgver="$version"
pkgver="\${_pkgver//-/}"
pkgrel=1
pkgdesc="Mullvad VPN (from RPM)"
arch=("$ARCH")
license=('GPL3')
options=('!strip' '!debug')
source=("$rpm_filename")
sha256sums=('SKIP')

package() {
    # bsdtar can extract RPMs directly
    bsdtar -xf "\$srcdir/$rpm_filename" -C "\$pkgdir"
}
EOF
}

# === MAIN SCRIPT ===

echo "[1/6] Discovering latest Mullvad VPN version..."
LATEST_RPM_FILENAME=$(curl -sL "$REPO_URL" | grep -o 'MullvadVPN-[0-9.]*_x86_64.rpm' | sort -V | tail -n 1)

if [[ -z "$LATEST_RPM_FILENAME" ]]; then
    echo "Error: Could not find the latest Mullvad VPN RPM file." >&2
    exit 1
fi
echo "Found latest version: $LATEST_RPM_FILENAME"

echo "[2/6] Determining new package version..."
VERSION=$(get_next_version)
echo "Building Arch package version: $VERSION"

echo "[3/6] Downloading Mullvad VPN RPM..."
curl $CURL_FLAGS -o "$TMP_DIR/$LATEST_RPM_FILENAME" "$REPO_URL/$LATEST_RPM_FILENAME"

echo "[4/6] Creating PKGBUILD..."
create_pkgbuild "$VERSION" "$LATEST_RPM_FILENAME"

echo "[5/6] Building and installing Arch package..."
cd "$TMP_DIR"
makepkg --force --clean --install --noconfirm

echo "[6/6] Enabling and starting Mullvad VPN daemon..."
sudo systemctl enable --now mullvad-daemon

# Save the new version for the next run
echo "$VERSION" > "$VERSION_FILE"

echo "✅ Mullvad VPN ($LATEST_RPM_FILENAME) updated to package version $VERSION successfully."
