#!/bin/bash
set -euo pipefail

# Configuration
REPO_OWNER="nathansandev"
REPO_NAME="ii"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
VERSION="${VERSION:-latest}"
BUILD_FROM_SOURCE=false
RESOLVED_VERSION=""
PREV_BIN_BACKUP=""

# System directories (require sudo)
SYSTEM_CONFIG_DIR="/etc/ii"
SYSTEM_DATA_DIR="/var/lib/ii"
SYSTEM_CACHE_DIR="/var/cache/ii"
SYSTEM_LOG_DIR="/var/log/ii"

# User directories (no sudo required)
USER_CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/ii"
USER_DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ii"
USER_CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/ii"

# Secure temp directory creation
TMP_BASE=$(mktemp -d /tmp/ii-install.XXXXXX)
trap 'rm -rf "$TMP_BASE"' EXIT INT TERM
TMP_BIN="$TMP_BASE/ii-bin"
TMP_CHECKSUMS="$TMP_BASE/checksums"

# Detect Linux distribution
detect_distro() {
    if [ -f /etc/os-release ]; then
        . /etc/os-release
        case "$ID" in
            arch|manjaro|endeavouros)
                echo "arch"
                ;;
            debian|ubuntu|linuxmint|pop)
                echo "debian"
                ;;
            fedora|rhel|centos|rocky|alma)
                echo "fedora"
                ;;
            opensuse|sles)
                echo "opensuse"
                ;;
            *)
                echo "unknown"
                ;;
        esac
    elif [ -f /etc/arch-release ]; then
        echo "arch"
    elif [ -f /etc/debian_version ]; then
        echo "debian"
    elif [ -f /etc/fedora-release ]; then
        echo "fedora"
    elif [ -f /etc/SuSE-release ]; then
        echo "opensuse"
    else
        echo "unknown"
    fi
}

# Explicit TLS 1.2+ for all curl operations
curl_secure() {
    curl --proto '=https' --tlsv1.2 -fsSL "$@"
}

resolve_version_tag() {
    local requested="$1"
    if [ "$requested" = "latest" ]; then
        local latest_tag
        latest_tag=$(curl_secure "https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest" \
            | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)
        if [ -z "$latest_tag" ]; then
            echo "ERROR: Failed to resolve latest release tag." >&2
            exit 1
        fi
        echo "$latest_tag"
        return 0
    fi

    if [[ "$requested" == v* ]]; then
        echo "$requested"
    else
        echo "v${requested}"
    fi
}

# Download with mandatory checksum verification
download_release() {
    local requested_version="$1"
    local distro="$2"
    local version_tag
    version_tag=$(resolve_version_tag "$requested_version")
    RESOLVED_VERSION="$version_tag"
    local base_url="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/download/${version_tag}"

    # Map distro names to binary suffixes
    local suffix=""
    case "$distro" in
        arch)    suffix="arch" ;;
        debian)  suffix="debian" ;;
        fedora)  suffix="fedora" ;;
        opensuse) suffix="opensuse" ;;
        *)       suffix="static" ;;  # fallback to static
    esac

    # Always download checksums first.
    if ! curl_secure -o "$TMP_CHECKSUMS" "${base_url}/SHA256SUMS" 2>/dev/null; then
        echo "ERROR: Cannot download checksums. Use -b flag to build from source locally." >&2
        exit 1
    fi

    local archive_name="ii-${version_tag}-x86_64-${suffix}.tar.gz"
    local archive_path="$TMP_BASE/$archive_name"

    if ! curl_secure -o "$archive_path" "${base_url}/${archive_name}"; then
        echo "Distro-specific binary not found, trying static build..." >&2
        archive_name="ii-${version_tag}-x86_64-static.tar.gz"
        archive_path="$TMP_BASE/$archive_name"
        curl_secure -o "$archive_path" "${base_url}/${archive_name}"
    fi

    local expected_checksum
    expected_checksum=$(awk -v f="$archive_name" '$2 == f || $2 == "*"f {print $1; exit}' "$TMP_CHECKSUMS")
    if [ -z "$expected_checksum" ]; then
        echo "ERROR: Missing checksum entry for ${archive_name} in SHA256SUMS." >&2
        exit 1
    fi

    local actual_checksum
    actual_checksum=$(sha256sum "$archive_path" | awk '{print $1}')
    if [ "$actual_checksum" != "$expected_checksum" ]; then
        echo "ERROR: Checksum verification failed for ${archive_name}." >&2
        echo "Expected: $expected_checksum" >&2
        echo "Actual:   $actual_checksum" >&2
        exit 1
    fi

    if file "$archive_path" | grep -q "gzip"; then
        tar -xzf "$archive_path" -C "$TMP_BASE"
        TMP_BIN="$TMP_BASE/ii"
    else
        TMP_BIN="$archive_path"
    fi
}

# Build from source using cargo
build_from_source() {
    echo "Building ii from source..."

    # Check if cargo is available
    if ! command -v cargo &> /dev/null; then
        echo "ERROR: cargo not found. Please install Rust toolchain first." >&2
        echo "Visit: https://rustup.rs/" >&2
        exit 1
    fi

    # Detect distro for appropriate features
    local distro=$(detect_distro)
    local features="backend"

    echo "Detected distro: $distro"

    # Build release version with appropriate features
    echo "Running: cargo build --release --features $features"
    if ! cargo build --release --features "$features"; then
        echo "ERROR: Build failed. Please check the error messages above." >&2
        exit 1
    fi

    # Copy the built binary to temp location for consistency
    cp target/release/ii "$TMP_BIN"
    RESOLVED_VERSION=$(git describe --tags --abbrev=0 2>/dev/null || echo "${VERSION}")
    echo "Build completed successfully."
}

# Create system directories with sudo
create_system_directories() {
    echo "Creating system directories..."

    # Check if sudo is available
    if ! command -v sudo &> /dev/null; then
        echo "WARNING: sudo not found. System directories will not be created." >&2
        echo "Please create system directories manually or run as root." >&2
        return 0
    fi

    # Create system directories with sudo
    sudo mkdir -p "$SYSTEM_CONFIG_DIR"
    sudo mkdir -p "$SYSTEM_DATA_DIR"
    sudo mkdir -p "$SYSTEM_CACHE_DIR"
    sudo mkdir -p "$SYSTEM_LOG_DIR"

    # Set permissions (0o755 - readable/executable by all, writable by owner)
    sudo chmod 755 "$SYSTEM_CONFIG_DIR"
    sudo chmod 755 "$SYSTEM_DATA_DIR"
    sudo chmod 755 "$SYSTEM_CACHE_DIR"
    sudo chmod 755 "$SYSTEM_LOG_DIR"

    # Set ownership to root:ii (create ii group if it doesn't exist)
    GROUP_OWNER="root:root"
    if ! getent group ii &> /dev/null; then
        if sudo groupadd -r ii 2>/dev/null; then
            GROUP_OWNER="root:ii"
        else
            echo "Warning: Could not create 'ii' group. Using root ownership." >&2
        fi
    else
        GROUP_OWNER="root:ii"
    fi
    sudo chown "$GROUP_OWNER" "$SYSTEM_CONFIG_DIR" 2>/dev/null || sudo chown root:root "$SYSTEM_CONFIG_DIR"
    sudo chown "$GROUP_OWNER" "$SYSTEM_DATA_DIR" 2>/dev/null || sudo chown root:root "$SYSTEM_DATA_DIR"
    sudo chown "$GROUP_OWNER" "$SYSTEM_CACHE_DIR" 2>/dev/null || sudo chown root:root "$SYSTEM_CACHE_DIR"
    sudo chown "$GROUP_OWNER" "$SYSTEM_LOG_DIR" 2>/dev/null || sudo chown root:root "$SYSTEM_LOG_DIR"

    echo "System directories created successfully."
}

# Create user directories without sudo
create_user_directories() {
    echo "Creating user directories..."

    # Create user directories
    mkdir -p "$USER_CONFIG_DIR"
    mkdir -p "$USER_DATA_DIR"
    mkdir -p "$USER_CACHE_DIR"

    # Set permissions (0o755 - readable/executable by all, writable by owner)
    chmod 755 "$USER_CONFIG_DIR"
    chmod 755 "$USER_DATA_DIR"
    chmod 755 "$USER_CACHE_DIR"

    echo "User directories created successfully."
}

# Install verified binary
install_binary() {
    local target="${INSTALL_DIR}/ii"
    if [ -f "$target" ]; then
        PREV_BIN_BACKUP="$TMP_BASE/ii.prev.backup"
        cp "$target" "$PREV_BIN_BACKUP"
    fi

    # Check if we need sudo for installation
    if [ -w "${INSTALL_DIR}" ]; then
        install -m 755 "$TMP_BIN" "$target"
    else
        sudo install -m 755 "$TMP_BIN" "$target"
    fi
    echo "Installed ii to $target"
}

rollback_install() {
    local target="${INSTALL_DIR}/ii"
    if [ -n "$PREV_BIN_BACKUP" ] && [ -f "$PREV_BIN_BACKUP" ]; then
        if [ -w "${INSTALL_DIR}" ]; then
            cp "$PREV_BIN_BACKUP" "$target"
        else
            sudo cp "$PREV_BIN_BACKUP" "$target"
        fi
    fi
}

register_self_package() {
    local ii_bin="${INSTALL_DIR}/ii"
    local repo_url="https://github.com/${REPO_OWNER}/${REPO_NAME}"

    if ! "$ii_bin" internal-worker register-self \
        --version "${RESOLVED_VERSION}" \
        --binary-path "$ii_bin" \
        --repository-url "$repo_url"; then
        echo "ERROR: Installed binary but failed to register ii in database." >&2
        echo "Rolling back binary installation..." >&2
        rollback_install
        exit 1
    fi
}

main() {
    # Detect distro for release downloads
    local distro
    distro=$(detect_distro)
    echo "Detected distribution: $distro"

    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case $1 in
            -b|--build)
                BUILD_FROM_SOURCE=true
                shift
                ;;
            *)
                VERSION="$1"
                shift
                ;;
        esac
    done

    # Build or download binary first (before asking for sudo)
    if [ "$BUILD_FROM_SOURCE" = true ]; then
        build_from_source
    else
        download_release "$VERSION" "$distro"
    fi

    # Create directories and install (sudo only needed here)
    create_system_directories
    create_user_directories
    install_binary
    register_self_package

    echo ""
    echo "Installation complete!"
    echo ""
    echo "System-wide directories (require sudo):"
    echo "  Configuration: $SYSTEM_CONFIG_DIR"
    echo "  Data:         $SYSTEM_DATA_DIR"
    echo "  Cache:        $SYSTEM_CACHE_DIR"
    echo "  Logs:         $SYSTEM_LOG_DIR"
    echo ""
    echo "User-local directories (no sudo required):"
    echo "  Configuration: $USER_CONFIG_DIR"
    echo "  Data:         $USER_DATA_DIR"
    echo "  Cache:        $USER_CACHE_DIR"
    echo ""
    echo "Use --system flag for system-wide operations (requires root/sudo)"
    echo "Use --user flag for user-local operations (no sudo required)"
    echo "Without flags, ii auto-detects: system mode when running as root, user mode otherwise"
}

main "$@"
