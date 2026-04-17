#!/bin/bash
set -euo pipefail

# Configuration
REPO_OWNER="nathansandev"
REPO_NAME="ii"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
VERSION="${VERSION:-latest}"
BUILD_FROM_SOURCE=false
BUILD_FEATURES="${BUILD_FEATURES:-backend}"
RESOLVED_VERSION=""
PREV_BIN_BACKUP=""
HAS_SUDO=false
INSTALLATION_FAILED=false
UNINSTALL_MODE=false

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
trap 'cleanup_on_error' EXIT INT TERM
TMP_BIN="$TMP_BASE/ii-bin"
TMP_CHECKSUMS="$TMP_BASE/checksums"

# Detect system architecture
detect_architecture() {
    local arch
    arch=$(uname -m)
    case "$arch" in
        x86_64)
            echo "x86_64"
            ;;
        *)
            echo "unsupported"
            ;;
    esac
}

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

# Check if sudo is available
check_sudo_availability() {
    if command -v sudo >/dev/null 2>&1; then
        HAS_SUDO=true
    else
        HAS_SUDO=false
    fi
}

# Run command with sudo if available
run_sudo() {
    if [ "$HAS_SUDO" = true ]; then
        sudo "$@"
    else
        "$@"
    fi
}

# Require sudo for critical operations
require_sudo() {
    if [ "$HAS_SUDO" = false ]; then
        echo "ERROR: sudo is required for this operation but is not available." >&2
        echo "Please install sudo or run this script as root." >&2
        exit 1
    fi
}

# Show comprehensive help information
show_help() {
    cat <<EOF
ii Installation Script

USAGE:
    install.sh [OPTIONS] [VERSION]

OPTIONS:
    -b, --build              Build from source instead of downloading release
    -f, --features <FLAGS>   Specify build features (default: backend)
    -h, --help               Show this help message
    --install-dir <PATH>     Override installation directory (default: /usr/local/bin)
    --uninstall              Uninstall ii from the system

ARGUMENTS:
    VERSION                  Version to install (default: latest)
                             Can be a version number (e.g., 1.0.0) or 'latest'

ENVIRONMENT VARIABLES:
    INSTALL_DIR              Override installation directory
    VERSION                  Override version to install
    BUILD_FEATURES           Override build features when using --build

EXAMPLES:
    # Install latest release
    install.sh

    # Install specific version
    install.sh 1.0.0

    # Build from source
    install.sh --build

    # Build from source with custom features
    install.sh --build --features "backend,ui"

    # Install to custom directory
    install.sh --install-dir ~/.local/bin

    # Uninstall ii
    install.sh --uninstall

SUPPORTED ARCHITECTURES:
    Pre-built binaries: x86_64 (AMD64)
    Build from source: Any architecture supported by Rust

For more information, visit: https://github.com/${REPO_OWNER}/${REPO_NAME}
EOF
}

# Explicit TLS 1.2+ for all curl operations
curl_secure() {
    curl --proto '=https' --tlsv1.2 -fsSL "$@"
}

resolve_version_tag() {
    local requested="$1"
    if [ "$requested" = "latest" ]; then
        local api_response_file="$TMP_BASE/api-response.json"

        # Use curl directly without -f so we can handle HTTP errors ourselves
        local http_status
        http_status=$(curl --proto '=https' --tlsv1.2 -sSL \
            -w "%{http_code}" \
            -o "$api_response_file" \
            "https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest" 2>/dev/null) || true

        if [ -z "$http_status" ]; then
            echo "ERROR: Failed to connect to GitHub API." >&2
            exit 1
        fi

        if [ "$http_status" = "403" ]; then
            echo "ERROR: GitHub API rate limit exceeded." >&2
            echo "" >&2
            echo "Solutions:" >&2
            echo "  1. Wait for the rate limit to reset (typically 1 hour)" >&2
            echo "  2. Specify an explicit version (e.g., install.sh 1.0.0)" >&2
            echo "  3. Build from source using --build flag" >&2
            exit 1
        elif [ "$http_status" != "200" ]; then
            echo "ERROR: GitHub API returned HTTP $http_status." >&2
            exit 1
        fi

        local latest_tag
        latest_tag=$(sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$api_response_file" | head -n1)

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
    local architecture="$3"
    local version_tag
    version_tag=$(resolve_version_tag "$requested_version")
    RESOLVED_VERSION="$version_tag"
    local base_url="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/download/${version_tag}"

    # Check for unsupported architecture
    if [ "$architecture" = "unsupported" ]; then
        echo "ERROR: Unsupported architecture for pre-built binaries: $(uname -m)" >&2
        echo "" >&2
        echo "Pre-built binaries are only available for:" >&2
        echo "  - x86_64 (AMD64)" >&2
        echo "" >&2
        echo "However, you can build ii from source on any architecture supported by Rust." >&2
        echo "" >&2
        echo "To install on this system, build from source:" >&2
        echo "  install.sh --build" >&2
        echo "" >&2
        echo "Build from source works on any architecture where Rust is available:" >&2
        echo "  - aarch64 (ARM64)" >&2
        echo "  - armv7l (ARMv7)" >&2
        echo "  - And others supported by the Rust toolchain" >&2
        exit 1
    fi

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
    # 2>/dev/null is appropriate here for testing optional downloads
    if ! curl_secure -o "$TMP_CHECKSUMS" "${base_url}/SHA256SUMS" 2>/dev/null; then
        echo "ERROR: Cannot download checksums. Use -b flag to build from source locally." >&2
        exit 1
    fi

    local archive_name="ii-${version_tag}-${architecture}-${suffix}.tar.gz"
    local archive_path="$TMP_BASE/$archive_name"

    if ! curl_secure -o "$archive_path" "${base_url}/${archive_name}"; then
        echo "Distro-specific binary not found, trying static build..." >&2
        archive_name="ii-${version_tag}-${architecture}-static.tar.gz"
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

        # Critical: Verify extracted binary exists and is valid
        if [ ! -f "$TMP_BASE/ii" ]; then
            echo "ERROR: Expected binary not found after extraction." >&2
            echo "Archive contents:" >&2
            tar -tzf "$archive_path" >&2
            exit 1
        fi

        if [ ! -s "$TMP_BASE/ii" ]; then
            echo "ERROR: Extracted binary is empty." >&2
            exit 1
        fi

        # Make the binary executable
        chmod +x "$TMP_BASE/ii"
        TMP_BIN="$TMP_BASE/ii"
    else
        TMP_BIN="$archive_path"
    fi

    # Final verification: ensure TMP_BIN exists and is not empty
    if [ ! -f "$TMP_BIN" ]; then
        echo "ERROR: Installation binary not found at expected location." >&2
        exit 1
    fi

    if [ ! -s "$TMP_BIN" ]; then
        echo "ERROR: Installation binary is empty." >&2
        exit 1
    fi
}

# Build from source using cargo
build_from_source() {
    echo "Building ii from source..."

    # Check if cargo is available
    # 2>/dev/null is appropriate for testing command existence
    if ! command -v cargo >/dev/null 2>&1; then
        echo "ERROR: cargo not found. Please install Rust toolchain first." >&2
        echo "Visit: https://rustup.rs/" >&2
        exit 1
    fi

    # Detect distro for appropriate features
    local distro=$(detect_distro)

    echo "Detected distro: $distro"
    echo "Build features: $BUILD_FEATURES"

    # Build release version with appropriate features
    echo "Running: cargo build --release --features $BUILD_FEATURES"
    if ! cargo build --release --features "$BUILD_FEATURES"; then
        echo "ERROR: Build failed. Please check the error messages above." >&2
        exit 1
    fi

    # Copy the built binary to temp location for consistency
    cp target/release/ii "$TMP_BIN"

    # Determine version with proper fallback
    if [ -d .git ]; then
        # Git repository exists - use git describe
        RESOLVED_VERSION=$(git describe --tags --abbrev=0 2>/dev/null || echo "dev-$(git rev-parse --short HEAD)")
    else
        # No git repository - use local development marker
        RESOLVED_VERSION="dev-local"
    fi

    echo "Build completed successfully (version: $RESOLVED_VERSION)."
}

# Create system directories with sudo
create_system_directories() {
    echo "Creating system directories..."

    # Check if sudo is available
    if [ "$HAS_SUDO" = false ]; then
        echo "WARNING: sudo not found. System directories will not be created." >&2
        echo "Please create system directories manually or run as root." >&2
        return 0
    fi

    # Create system directories
    run_sudo mkdir -p "$SYSTEM_CONFIG_DIR"
    run_sudo mkdir -p "$SYSTEM_DATA_DIR"
    run_sudo mkdir -p "$SYSTEM_CACHE_DIR"
    run_sudo mkdir -p "$SYSTEM_LOG_DIR"

    # Set permissions (0o755 - readable/executable by all, writable by owner)
    run_sudo chmod 755 "$SYSTEM_CONFIG_DIR"
    run_sudo chmod 755 "$SYSTEM_DATA_DIR"
    run_sudo chmod 755 "$SYSTEM_CACHE_DIR"
    run_sudo chmod 755 "$SYSTEM_LOG_DIR"

    # Set ownership to root:ii (create ii group if it doesn't exist)
    GROUP_OWNER="root:root"
    # 2>/dev/null is appropriate for testing group existence
    if ! getent group ii >/dev/null 2>&1; then
        # 2>/dev/null is appropriate for testing optional group creation
        if run_sudo groupadd -r ii 2>/dev/null; then
            GROUP_OWNER="root:ii"
        else
            echo "Warning: Could not create 'ii' group. Using root ownership." >&2
        fi
    else
        GROUP_OWNER="root:ii"
    fi
    run_sudo chown "$GROUP_OWNER" "$SYSTEM_CONFIG_DIR" 2>/dev/null || run_sudo chown root:root "$SYSTEM_CONFIG_DIR"
    run_sudo chown "$GROUP_OWNER" "$SYSTEM_DATA_DIR" 2>/dev/null || run_sudo chown root:root "$SYSTEM_DATA_DIR"
    run_sudo chown "$GROUP_OWNER" "$SYSTEM_CACHE_DIR" 2>/dev/null || run_sudo chown root:root "$SYSTEM_CACHE_DIR"
    run_sudo chown "$GROUP_OWNER" "$SYSTEM_LOG_DIR" 2>/dev/null || run_sudo chown root:root "$SYSTEM_LOG_DIR"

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

    # Verify/create install directory if needed
    if [ ! -d "$INSTALL_DIR" ]; then
        echo "Creating install directory: $INSTALL_DIR"
        if [ -w "$(dirname "$INSTALL_DIR")" ]; then
            mkdir -p "$INSTALL_DIR"
        else
            run_sudo mkdir -p "$INSTALL_DIR"
        fi
    fi

    if [ -f "$target" ]; then
        PREV_BIN_BACKUP="$TMP_BASE/ii.prev.backup"
        cp "$target" "$PREV_BIN_BACKUP"
    fi

    # Check if we need sudo for installation
    if [ -w "${INSTALL_DIR}" ]; then
        install -m 755 "$TMP_BIN" "$target"
    else
        run_sudo install -m 755 "$TMP_BIN" "$target"
    fi
    echo "Installed ii to $target"
}

# Uninstall binary and directories
uninstall_binary() {
    local target="${INSTALL_DIR}/ii"

    echo "This will uninstall ii from: $target"
    echo "It will also attempt to remove empty ii directories."
    echo ""
    read -p "Continue? (y/N) " -n 1 -r
    echo

    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        echo "Uninstall cancelled."
        exit 0
    fi

    # Remove the binary
    if [ -f "$target" ]; then
        echo "Removing binary: $target"
        if [ -w "$(dirname "$target")" ]; then
            rm -f "$target"
        else
            run_sudo rm -f "$target"
        fi
    else
        echo "Binary not found at: $target"
    fi

    # Remove empty system directories (using rmdir to only remove empty ones)
    echo "Removing empty system directories (if any)..."
    for dir in "$SYSTEM_LOG_DIR" "$SYSTEM_CACHE_DIR" "$SYSTEM_DATA_DIR" "$SYSTEM_CONFIG_DIR"; do
        if [ -d "$dir" ]; then
            if [ -w "$(dirname "$dir")" ]; then
                rmdir "$dir" 2>/dev/null && echo "  Removed: $dir" || true
            else
                run_sudo rmdir "$dir" 2>/dev/null && echo "  Removed: $dir" || true
            fi
        fi
    done

    # Remove empty user directories
    echo "Removing empty user directories (if any)..."
    for dir in "$USER_CACHE_DIR" "$USER_DATA_DIR" "$USER_CONFIG_DIR"; do
        if [ -d "$dir" ]; then
            rmdir "$dir" 2>/dev/null && echo "  Removed: $dir" || true
        fi
    done

    echo ""
    echo "Uninstall complete!"
    echo "Note: Non-empty directories were preserved."
}

# Rollback installation on failure
rollback_install() {
    local target="${INSTALL_DIR}/ii"

    echo "Rolling back installation..." >&2

    if [ -n "$PREV_BIN_BACKUP" ] && [ -f "$PREV_BIN_BACKUP" ]; then
        echo "Restoring previous binary from backup..." >&2
        if [ -w "${INSTALL_DIR}" ]; then
            cp "$PREV_BIN_BACKUP" "$target"
        else
            run_sudo cp "$PREV_BIN_BACKUP" "$target"
        fi
        echo "Previous binary restored." >&2
    elif [ -f "$target" ]; then
        echo "Removing partially installed binary..." >&2
        if [ -w "${INSTALL_DIR}" ]; then
            rm -f "$target"
        else
            run_sudo rm -f "$target"
        fi
        echo "Partial installation removed." >&2
    else
        echo "No installation to roll back." >&2
    fi
}

# Cleanup on error or successful exit
cleanup_on_error() {
    local exit_code=$?

    # Only rollback if installation failed
    if [ "$exit_code" -ne 0 ] && [ "$INSTALLATION_FAILED" = false ]; then
        rollback_install
    fi

    # Always clean up temp directory
    rm -rf "$TMP_BASE"
}

main() {
    # Detect system information
    local distro
    local architecture
    distro=$(detect_distro)
    architecture=$(detect_architecture)

    # Check sudo availability early
    check_sudo_availability

    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case $1 in
            -h|--help)
                show_help
                exit 0
                ;;
            -b|--build)
                BUILD_FROM_SOURCE=true
                shift
                ;;
            -f|--features)
                if [ -z "${2:-}" ] || [[ "${2:-}" == -* ]]; then
                    echo "ERROR: --features requires an argument." >&2
                    echo "Example: --features \"backend,frontend\"" >&2
                    exit 1
                fi
                BUILD_FEATURES="$2"
                shift 2
                ;;
            --install-dir)
                if [ -z "${2:-}" ] || [[ "${2:-}" == -* ]]; then
                    echo "ERROR: --install-dir requires a path argument." >&2
                    echo "Example: --install-dir /usr/local/bin" >&2
                    exit 1
                fi
                INSTALL_DIR="$2"
                shift 2
                ;;
            --uninstall)
                UNINSTALL_MODE=true
                shift
                ;;
            -*)
                echo "ERROR: Unknown option: $1" >&2
                echo "Use --help for usage information." >&2
                exit 1
                ;;
            *)
                VERSION="$1"
                shift
                ;;
        esac
    done

    # Handle uninstall mode
    if [ "$UNINSTALL_MODE" = true ]; then
        uninstall_binary
        exit 0
    fi

    # Display detected information
    echo "Detected distribution: $distro"
    echo "Detected architecture: $architecture"
    echo ""

    # Build or download binary first (before asking for sudo)
    if [ "$BUILD_FROM_SOURCE" = true ]; then
        build_from_source
    else
        download_release "$VERSION" "$distro" "$architecture"
    fi

    # Create directories and install (sudo only needed here)
    create_system_directories
    create_user_directories
    install_binary

    # Mark installation as successful
    INSTALLATION_FAILED=false

    echo ""
    echo "Installation complete!"
    echo ""
    echo "Version: $RESOLVED_VERSION"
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
