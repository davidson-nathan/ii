#!/bin/bash
#
# ii - Install It
#
# Installation script for Linux systems.
# - Download and install pre-built binaries
# - Build from source using cargo
# - Uninstall from the system
#
# Requirements:
#   - curl (for downloading releases)
#   - cargo (only for --build option)
#   - sudo (optional, for system-wide installation)
#
# Usage: ./install.sh [OPTIONS] [VERSION]
# Run with --help for full usage information.
#
#

# ==============================================================================
# STRICT MODE & ERROR HANDLING
# ==============================================================================

set -euo pipefail
IFS=$'\n\t'

# ==============================================================================
# SCRIPT METADATA
# ==============================================================================

readonly SCRIPT_NAME="Install It"
readonly REPO_OWNER="nathansandev"
readonly REPO_NAME="ii"
readonly MIN_BASH_VERSION=4

# Compute version from git tags (same logic as generate_version.sh)
compute_script_version() {
    # Check if we're in a git repo
    if ! git rev-parse --git-dir > /dev/null 2>&1; then
        echo "v0.0.0-dev"
        return
    fi

    # Try to find an exact tag match
    if tag=$(git describe --tags --exact-match --match "v[0-9]*.[0-9]*.[0-9]*" 2>/dev/null); then
        echo "$tag"
        return
    fi

    # Try to find the most recent tag
    if base=$(git describe --tags --abbrev=0 --match "v[0-9]*.[0-9]*.[0-9]*" 2>/dev/null); then
        count=$(git rev-list --count "$base"..HEAD 2>/dev/null || echo "0")
        sha=$(git rev-parse --short HEAD 2>/dev/null || echo "unknown")
        base_num=$(echo "$base" | sed 's/^v//')
        echo "v${base_num}-dev+${count}.${sha}"
        return
    fi

    # No tags exist - compute commits from initial commit
    count=$(git rev-list --count HEAD 2>/dev/null || echo "0")
    sha=$(git rev-parse --short HEAD 2>/dev/null || echo "unknown")
    echo "v0.0.0-dev+${count}.${sha}"
}

# Get script version from git
SCRIPT_VERSION=$(compute_script_version)

# ==============================================================================
# EXIT CODES
# ==============================================================================

readonly EXIT_SUCCESS=0
readonly EXIT_GENERAL_ERROR=1
readonly EXIT_INVALID_ARGS=2
readonly EXIT_DEPENDENCY_MISSING=3
readonly EXIT_NETWORK_ERROR=4
readonly EXIT_PERMISSION_DENIED=5
readonly EXIT_INSTALLATION_FAILED=6
readonly EXIT_USER_CANCELLED=130

# ==============================================================================
# CONFIGURATION DEFAULTS
# ==============================================================================

# Installation settings (can be overridden via environment or arguments)
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
VERSION="${VERSION:-latest}"
BUILD_FROM_SOURCE=false
BUILD_FEATURES="${BUILD_FEATURES:-cli}"
RESOLVED_VERSION=""
PREV_BIN_BACKUP=""
INSTALLATION_FAILED=false
UNINSTALL_MODE=false
USER_CANCELLED=false

# Logging settings
VERBOSE=false
QUIET=false
LOG_FILE=""
NO_COLOR=false

# Sudo detection
HAS_SUDO=false

# ==============================================================================
# SYSTEM DIRECTORIES
# ==============================================================================

# System directories (require sudo)
readonly SYSTEM_CONFIG_DIR="/etc/ii"
readonly SYSTEM_DATA_DIR="/var/lib/ii"
readonly SYSTEM_CACHE_DIR="/var/cache/ii"
readonly SYSTEM_LOG_DIR="/var/log/ii"

# User directories (no sudo required)
readonly USER_CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/ii"
readonly USER_DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ii"
readonly USER_CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/ii"

# ==============================================================================
# TEMPORARY FILES
# ==============================================================================

TMP_BASE=""
TMP_BIN=""
TMP_CHECKSUMS=""

# ==============================================================================
# COLOR DEFINITIONS
# ==============================================================================

# Check if colors should be disabled
if [[ -t 1 ]] && [[ "${NO_COLOR:-}" != "true" ]] && [[ ! "${TERM:-}" =~ ^(dumb|unknown)$ ]]; then
    readonly COLOR_RESET='\033[0m'
    readonly COLOR_BOLD='\033[1m'
    readonly COLOR_RED='\033[0;31m'
    readonly COLOR_GREEN='\033[0;32m'
    readonly COLOR_YELLOW='\033[0;33m'
    readonly COLOR_BLUE='\033[0;34m'
    readonly COLOR_MAGENTA='\033[0;35m'
    readonly COLOR_CYAN='\033[0;36m'
    readonly COLOR_WHITE='\033[0;37m'
    readonly COLOR_BOLD_RED='\033[1;31m'
    readonly COLOR_BOLD_GREEN='\033[1;32m'
    readonly COLOR_BOLD_YELLOW='\033[1;33m'
else
    readonly COLOR_RESET=''
    readonly COLOR_BOLD=''
    readonly COLOR_RED=''
    readonly COLOR_GREEN=''
    readonly COLOR_YELLOW=''
    readonly COLOR_BLUE=''
    readonly COLOR_MAGENTA=''
    readonly COLOR_CYAN=''
    readonly COLOR_WHITE=''
    readonly COLOR_BOLD_RED=''
    readonly COLOR_BOLD_GREEN=''
    readonly COLOR_BOLD_YELLOW=''
fi

# ==============================================================================
# OUTPUT FUNCTIONS
# ==============================================================================

# Print a formatted message
# Usage: print_message <level> <message>
print_message() {
    local level="$1"
    shift
    local message="$*"
    local prefix=""
    local color=""
    
    case "$level" in
        error)
            prefix="[ERROR]"
            color="$COLOR_BOLD_RED"
            ;;
        warn)
            prefix="[WARN]"
            color="$COLOR_YELLOW"
            ;;
        success)
            prefix="[OK]"
            color="$COLOR_GREEN"
            ;;
        info)
            prefix="[INFO]"
            color="$COLOR_CYAN"
            ;;
        debug)
            if [[ "$VERBOSE" != "true" ]]; then
                return
            fi
            prefix="[DEBUG]"
            color="$COLOR_MAGENTA"
            ;;
        step)
            prefix="→"
            color="$COLOR_BLUE"
            ;;
        *)
            prefix=""
            color=""
            ;;
    esac
    
    # Format output
    if [[ -n "$prefix" ]]; then
        printf "${color}%s${COLOR_RESET} %s\n" "$prefix" "$message"
    else
        printf "%s\n" "$message"
    fi
    
    # Log to file if enabled
    if [[ -n "$LOG_FILE" ]]; then
        local timestamp
        timestamp=$(date '+%Y-%m-%d %H:%M:%S')
        echo "[$timestamp] [$level] $message" >> "$LOG_FILE"
    fi
}

# Print error message and exit
# Usage: die <exit_code> <message>
die() {
    local exit_code="$1"
    shift
    print_message error "$*"
    exit "$exit_code"
}

# Print section header
# Usage: print_header <title>
print_header() {
    local title="$1"
    local width=60
    local padding=$(( (width - ${#title} - 2) / 2 ))
    
    echo ""
    printf "${COLOR_BOLD}${COLOR_CYAN}%${width}s${COLOR_RESET}\n" | tr ' ' '='
    printf "${COLOR_BOLD}${COLOR_CYAN}%${padding}s %s %${padding}s${COLOR_RESET}\n" "" "$title" ""
    printf "${COLOR_BOLD}${COLOR_CYAN}%${width}s${COLOR_RESET}\n" | tr ' ' '='
    echo ""
}

# Print a progress step
# Usage: print_step <message>
print_step() {
    print_message step "$*"
}

# Print success message
# Usage: print_success <message>
print_success() {
    print_message success "$*"
}

# Print warning message
# Usage: print_warning <message>
print_warning() {
    print_message warn "$*"
}

# Print info message (respects quiet mode)
# Usage: print_info <message>
print_info() {
    if [[ "$QUIET" != "true" ]]; then
        print_message info "$*"
    fi
}

# Print debug message (only in verbose mode)
# Usage: print_debug <message>
print_debug() {
    print_message debug "$*"
}

# ==============================================================================
# UTILITY FUNCTIONS
# ==============================================================================

# Check if a command exists
# Usage: command_exists <command>
command_exists() {
    command -v "$1" &>/dev/null
}

# Check Bash version compatibility
check_bash_version() {
    if [[ "${BASH_VERSINFO[0]}" -lt "$MIN_BASH_VERSION" ]]; then
        die "$EXIT_DEPENDENCY_MISSING" \
            "Bash version $MIN_BASH_VERSION or higher is required. Current: ${BASH_VERSION}"
    fi
}

# Optional integrity check for this install script.
# Set II_INSTALL_SHA256 to the expected SHA-256 of install.sh (hex, no prefix).
# Only works when the script is executed as a regular file (not piped to bash).
# Usage: verify_script_integrity
verify_script_integrity() {
    local expected="${II_INSTALL_SHA256:-}"
    if [[ -z "$expected" ]]; then
        return 0
    fi

    expected="${expected#sha256:}"
    expected=$(echo "$expected" | tr '[:upper:]' '[:lower:]')

    local script_path="${BASH_SOURCE[0]:-}"
    if [[ -z "$script_path" ]] || [[ ! -f "$script_path" ]]; then
        die "$EXIT_INSTALLATION_FAILED" \
            "II_INSTALL_SHA256 is set but this script is not a regular file." \
            "Download install.sh, verify its checksum, then run it from disk."
    fi

    if ! command_exists sha256sum; then
        die "$EXIT_DEPENDENCY_MISSING" \
            "sha256sum is required to verify install script integrity."
    fi

    local actual
    actual=$(sha256sum "$script_path" | awk '{print $1}' | tr '[:upper:]' '[:lower:]')

    if [[ "$actual" != "$expected" ]]; then
        die "$EXIT_INSTALLATION_FAILED" \
            "Install script integrity check failed." \
            "Expected: $expected" \
            "Actual:   $actual"
    fi

    print_success "Install script integrity verified"
}

# Initialize temporary directory
init_temp_dir() {
    TMP_BASE=$(mktemp -d /tmp/ii-install.XXXXXX)
    TMP_BIN="$TMP_BASE/ii-bin"
    TMP_CHECKSUMS="$TMP_BASE/checksums"
    print_debug "Created temporary directory: $TMP_BASE"
}

# ==============================================================================
# CLEANUP & SIGNAL HANDLING
# ==============================================================================

# Handle user interruption (Ctrl+C, etc.)
handle_interrupt() {
    USER_CANCELLED=true
    echo ""
    print_warning "Installation cancelled by user."
    print_info "Cleaning up temporary files..."
    [[ -n "$TMP_BASE" ]] && rm -rf "$TMP_BASE"
    exit "$EXIT_USER_CANCELLED"
}

# Cleanup on error or exit
cleanup_on_exit() {
    local exit_code=$?
    
    # Skip cleanup if user cancelled (already handled)
    if [[ "$exit_code" -eq "$EXIT_USER_CANCELLED" ]]; then
        return
    fi
    
    # Rollback on failure
    if [[ "$exit_code" -ne 0 ]] && [[ "$INSTALLATION_FAILED" = false ]] && [[ "$USER_CANCELLED" = false ]]; then
        rollback_install
    fi
    
    # Clean temp directory
    [[ -n "$TMP_BASE" ]] && rm -rf "$TMP_BASE"
}

# Set up signal handlers
setup_signal_handlers() {
    trap handle_interrupt INT TERM
    trap cleanup_on_exit EXIT
}

# ==============================================================================
# SYSTEM DETECTION FUNCTIONS
# ==============================================================================

# Detect system architecture
# Returns: x86_64 or unsupported
detect_architecture() {
    local arch
    arch=$(uname -m)
    
    case "$arch" in
        x86_64|amd64)
            echo "x86_64"
            ;;
        aarch64|arm64)
            echo "aarch64"
            ;;
        armv7l|armv7)
            echo "armv7"
            ;;
        *)
            echo "unsupported"
            ;;
    esac
}

# Detect Linux distribution
# Returns: arch, debian, fedora, opensuse, or unknown
detect_distro() {
    if [[ -f /etc/os-release ]]; then
        source /etc/os-release
        case "$ID" in
            arch|manjaro|endeavouros|garuda)
                echo "arch"
                ;;
            debian|ubuntu|linuxmint|pop|elementary|kali)
                echo "debian"
                ;;
            fedora|rhel|centos|rocky|alma|ol)
                echo "fedora"
                ;;
            opensuse*|sles|sled)
                echo "opensuse"
                ;;
            *)
                echo "unknown"
                ;;
        esac
    elif [[ -f /etc/arch-release ]]; then
        echo "arch"
    elif [[ -f /etc/debian_version ]]; then
        echo "debian"
    elif [[ -f /etc/fedora-release ]]; then
        echo "fedora"
    elif [[ -f /etc/SuSE-release ]]; then
        echo "opensuse"
    else
        echo "unknown"
    fi
}

# Check if sudo is available and user has permissions
check_sudo_availability() {
    if command_exists sudo; then
        # Test if user can use sudo (may prompt for password)
        if sudo -n true 2>/dev/null || [[ $EUID -eq 0 ]]; then
            HAS_SUDO=true
        else
            HAS_SUDO=true  # sudo exists, will prompt when needed
        fi
    else
        HAS_SUDO=false
    fi
    
    print_debug "Sudo available: $HAS_SUDO"
}

# Run command with sudo if available
# Usage: run_sudo <command> [args...]
run_sudo() {
    if [[ "$USER_CANCELLED" = true ]]; then
        return 1
    fi
    
    if [[ "$HAS_SUDO" = true ]]; then
        sudo "$@"
    else
        "$@"
    fi
}

# Require sudo for critical operations
require_sudo() {
    if [[ "$USER_CANCELLED" = true ]]; then
        handle_interrupt
    fi
    
    if [[ "$HAS_SUDO" = false ]]; then
        die "$EXIT_PERMISSION_DENIED" \
            "This operation requires sudo. Please install sudo or run as root."
    fi
}

# ==============================================================================
# NETWORK FUNCTIONS
# ==============================================================================

# Secure curl wrapper with TLS 1.2+
# Usage: curl_secure <url> [curl_options...]
curl_secure() {
    curl --proto '=https' --tlsv1.2 -fsSL "$@"
}

# Resolve version tag from GitHub
# Usage: resolve_version_tag <version>
resolve_version_tag() {
    local requested="$1"
    
    if [[ "$requested" == "latest" ]]; then
        local api_url="https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest"
        local api_response_file="$TMP_BASE/api-response.json"
        
        print_debug "Fetching latest release from GitHub API..."
        
        local http_status
        http_status=$(curl --proto '=https' --tlsv1.2 -sSL \
            -w "%{http_code}" \
            -o "$api_response_file" \
            "$api_url" 2>/dev/null) || true
        
        if [[ -z "$http_status" ]]; then
            die "$EXIT_NETWORK_ERROR" "Failed to connect to GitHub API. Check your internet connection."
        fi
        
        if [[ "$http_status" == "403" ]]; then
            die "$EXIT_NETWORK_ERROR" \
                "GitHub API rate limit exceeded." \
                "Solutions:" \
                "  1. Wait for rate limit reset (typically 1 hour)" \
                "  2. Specify explicit version: install.sh 1.0.0" \
                "  3. Build from source: install.sh --build"
        elif [[ "$http_status" != "200" ]]; then
            die "$EXIT_NETWORK_ERROR" "GitHub API returned HTTP $http_status."
        fi
        
        local latest_tag
        latest_tag=$(sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$api_response_file" | head -n1)
        
        if [[ -z "$latest_tag" ]]; then
            die "$EXIT_GENERAL_ERROR" "Failed to parse latest release tag from GitHub API response."
        fi
        
        echo "$latest_tag"
        return 0
    fi
    
    # Add 'v' prefix if not present
    if [[ "$requested" == v* ]]; then
        echo "$requested"
    else
        echo "v${requested}"
    fi
}

# ==============================================================================
# DOWNLOAD & VERIFICATION FUNCTIONS
# ==============================================================================

# Download and verify release binary
# Usage: download_release <version> <distro> <architecture>
download_release() {
    local requested_version="$1"
    local distro="$2"
    local architecture="$3"
    
    print_header "Downloading Release"
    
    # Resolve version
    local version_tag
    version_tag=$(resolve_version_tag "$requested_version")
    RESOLVED_VERSION="$version_tag"
    print_info "Version: $RESOLVED_VERSION"
    
    # Check architecture support
    if [[ "$architecture" == "unsupported" ]]; then
        print_warning "Unsupported architecture: $(uname -m)"
        print_info "Pre-built binaries available for: x86_64, aarch64, armv7"
        print_info "You can build from source instead: install.sh --build"
        die "$EXIT_INSTALLATION_FAILED" "No pre-built binary available for $(uname -m)"
    fi
    
    # Map distro to binary suffix
    local suffix
    case "$distro" in
        arch)      suffix="arch" ;;
        debian)    suffix="debian" ;;
        fedora)    suffix="fedora" ;;
        opensuse)  suffix="opensuse" ;;
        *)         suffix="static" ;;
    esac
    
    local base_url="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/download/${version_tag}"
    
    # Download checksums
    print_step "Downloading checksums..."
    if ! curl_secure -o "$TMP_CHECKSUMS" "${base_url}/SHA256SUMS" 2>/dev/null; then
        die "$EXIT_NETWORK_ERROR" \
            "Failed to download checksums." \
            "Try building from source: install.sh --build"
    fi

    # Optional authenticity check when cosign is installed
    if command -v cosign >/dev/null 2>&1; then
        print_step "Verifying SHA256SUMS signature with cosign..."
        local sig_path cert_path
        sig_path="$TMP_BASE/SHA256SUMS.sig"
        cert_path="$TMP_BASE/SHA256SUMS.pem"
        if curl_secure -o "$sig_path" "${base_url}/SHA256SUMS.sig" 2>/dev/null \
            && curl_secure -o "$cert_path" "${base_url}/SHA256SUMS.pem" 2>/dev/null; then
            if cosign verify-blob \
                --certificate-identity-regexp "https://github.com/${REPO_OWNER}/${REPO_NAME}/\\.github/workflows/release\\.yml@.*" \
                --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
                --certificate "$cert_path" \
                --signature "$sig_path" \
                "$TMP_CHECKSUMS"; then
                print_success "Release checksums signature verified"
            else
                die "$EXIT_INSTALLATION_FAILED" \
                    "cosign signature verification failed for SHA256SUMS." \
                    "If this is unexpected, do not install and report via SECURITY.md."
            fi
        else
            print_warning "cosign is installed but signature files were not found for this release; continuing with checksum integrity only."
        fi
    else
        print_info "cosign not found; verifying integrity via SHA256SUMS only (install cosign for authenticity checks)."
    fi
    
    # Try distro-specific binary, fallback to static
    local archive_name="ii-${version_tag}-${architecture}-${suffix}.tar.gz"
    local archive_path="$TMP_BASE/$archive_name"
    
    print_step "Downloading binary for $distro..."
    if ! curl_secure -o "$archive_path" "${base_url}/${archive_name}"; then
        print_info "Distro-specific binary not found, trying static build..."
        archive_name="ii-${version_tag}-${architecture}-static.tar.gz"
        archive_path="$TMP_BASE/$archive_name"
        curl_secure -o "$archive_path" "${base_url}/${archive_name}"
    fi
    
    # Verify checksum
    print_step "Verifying checksum..."
    local expected_checksum
    expected_checksum=$(awk -v f="$archive_name" '$2 == f || $2 == "*"f {print $1; exit}' "$TMP_CHECKSUMS")
    
    if [[ -z "$expected_checksum" ]]; then
        die "$EXIT_INSTALLATION_FAILED" "Missing checksum for ${archive_name} in SHA256SUMS."
    fi
    
    local actual_checksum
    actual_checksum=$(sha256sum "$archive_path" | awk '{print $1}')
    
    if [[ "$actual_checksum" != "$expected_checksum" ]]; then
        die "$EXIT_INSTALLATION_FAILED" \
            "Checksum verification failed!" \
            "Expected: $expected_checksum" \
            "Actual:   $actual_checksum"
    fi
    
    print_success "Checksum verified"
    
    # Extract archive
    print_step "Extracting archive..."
    if file "$archive_path" | grep -q "gzip"; then
        tar -xzf "$archive_path" -C "$TMP_BASE"
        
        # Verify extracted binary
        if [[ ! -f "$TMP_BASE/ii" ]]; then
            die "$EXIT_INSTALLATION_FAILED" \
                "Binary not found after extraction." \
                "Archive contents: $(tar -tzf "$archive_path" | tr '\n' ' ')"
        fi
        
        if [[ ! -s "$TMP_BASE/ii" ]]; then
            die "$EXIT_INSTALLATION_FAILED" "Extracted binary is empty."
        fi
        
        chmod +x "$TMP_BASE/ii"
        TMP_BIN="$TMP_BASE/ii"
    else
        TMP_BIN="$archive_path"
    fi
    
    print_success "Binary downloaded and verified"
}

# ==============================================================================
# BUILD FUNCTIONS
# ==============================================================================

# Build from source using cargo
build_from_source() {
    print_header "Building from Source"

    # Check for cargo
    if ! command_exists cargo; then
        die "$EXIT_DEPENDENCY_MISSING" \
            "cargo not found. Install Rust toolchain: https://rustup.rs/"
    fi

    local distro
    distro=$(detect_distro)

    print_info "Distribution: $distro"
    print_info "Build features: $BUILD_FEATURES"
    print_info "Version: $SCRIPT_VERSION"
    echo ""

    # Run cargo build and show all output
    print_step "Running: cargo build --release --features $BUILD_FEATURES"
    echo ""

    if ! cargo build --release --features "$BUILD_FEATURES"; then
        die "$EXIT_INSTALLATION_FAILED" "Build failed. Check error messages above."
    fi

    # Copy binary to temp location
    cp target/release/ii "$TMP_BIN"

    # Use the same version logic as the script
    RESOLVED_VERSION="$SCRIPT_VERSION"

    echo ""
    print_success "Build completed successfully"
    print_info "Binary: target/release/ii"
    print_info "Version: $RESOLVED_VERSION"
}

# ==============================================================================
# DIRECTORY MANAGEMENT FUNCTIONS
# ==============================================================================

# Create system directories (requires sudo)
create_system_directories() {
    print_header "Creating System Directories"
    
    if [[ "$HAS_SUDO" = false ]]; then
        print_warning "sudo not available. Skipping system directories."
        print_info "Create manually or run as root for system-wide installation."
        return 0
    fi
    
    print_step "Creating directories..."
    
    for dir in "$SYSTEM_CONFIG_DIR" "$SYSTEM_DATA_DIR" "$SYSTEM_CACHE_DIR" "$SYSTEM_LOG_DIR"; do
        run_sudo mkdir -p "$dir"
        run_sudo chmod 755 "$dir"
    done
    
    # Set up ii group for shared access
    local group_owner="root:root"
    if ! getent group ii &>/dev/null; then
        if run_sudo groupadd -r ii 2>/dev/null; then
            group_owner="root:ii"
        else
            print_warning "Could not create 'ii' group. Using root ownership."
        fi
    else
        group_owner="root:ii"
    fi
    
    for dir in "$SYSTEM_CONFIG_DIR" "$SYSTEM_DATA_DIR" "$SYSTEM_CACHE_DIR" "$SYSTEM_LOG_DIR"; do
        run_sudo chown "$group_owner" "$dir" 2>/dev/null || \
            run_sudo chown root:root "$dir"
    done
    
    print_success "System directories created"
}

# Create user directories (no sudo required)
create_user_directories() {
    print_header "Creating User Directories"
    
    print_step "Creating directories..."
    
    for dir in "$USER_CONFIG_DIR" "$USER_DATA_DIR" "$USER_CACHE_DIR"; do
        mkdir -p "$dir"
        chmod 755 "$dir"
    done
    
    print_success "User directories created"
}

# ==============================================================================
# INSTALLATION FUNCTIONS
# ==============================================================================

# Install the binary
install_binary() {
    print_header "Installing Binary"
    
    local target="${INSTALL_DIR}/ii"
    
    # Create install directory if needed
    if [[ ! -d "$INSTALL_DIR" ]]; then
        print_step "Creating install directory: $INSTALL_DIR"
        if [[ -w "$(dirname "$INSTALL_DIR")" ]]; then
            mkdir -p "$INSTALL_DIR"
        else
            run_sudo mkdir -p "$INSTALL_DIR"
        fi
    fi
    
    # Backup existing binary
    if [[ -f "$target" ]]; then
        PREV_BIN_BACKUP="$TMP_BASE/ii.prev.backup"
        cp "$target" "$PREV_BIN_BACKUP"
        print_info "Backed up existing binary"
    fi
    
    # Install binary
    print_step "Installing to $target..."
    if [[ -w "$INSTALL_DIR" ]]; then
        install -m 755 "$TMP_BIN" "$target"
    else
        run_sudo install -m 755 "$TMP_BIN" "$target"
    fi
    
    print_success "Binary installed to $target"
}

# Rollback installation on failure
rollback_install() {
    local target="${INSTALL_DIR}/ii"
    
    print_warning "Rolling back installation..."
    
    if [[ -n "$PREV_BIN_BACKUP" ]] && [[ -f "$PREV_BIN_BACKUP" ]]; then
        print_info "Restoring previous binary..."
        if [[ -w "$INSTALL_DIR" ]]; then
            cp "$PREV_BIN_BACKUP" "$target"
        else
            run_sudo cp "$PREV_BIN_BACKUP" "$target"
        fi
        print_info "Previous binary restored"
    elif [[ -f "$target" ]]; then
        print_info "Removing partially installed binary..."
        if [[ -w "$INSTALL_DIR" ]]; then
            rm -f "$target"
        else
            run_sudo rm -f "$target"
        fi
    else
        print_info "No installation to roll back"
    fi
}

# ==============================================================================
# UNINSTALL FUNCTIONS
# ==============================================================================

# Uninstall ii from the system.
# Tries the canonical `ii self-uninstall` subcommand first.
# Falls back to direct removal if the binary is unavailable.
uninstall_binary() {
    print_header "Uninstalling ii"

    # Prefer the Rust subcommand when the binary works.
    if command -v ii >/dev/null 2>&1; then
        print_info "Found ii binary; using self-uninstall..."
        if ii self-uninstall -y; then
            print_success "Uninstall complete"
            return 0
        fi
        print_warning "ii self-uninstall failed; falling back to direct removal."
        echo ""
    fi

    # Fallback: direct removal (broken binary, or not in PATH).
    local target="${INSTALL_DIR}/ii"

    print_info "Fallback: removing binary and empty directories only."
    print_info "For a complete removal (man page, completions, data),"
    print_info "build from source and run: sudo make uninstall"
    echo ""

    # Confirm uninstallation
    if [[ "$QUIET" != "true" ]]; then
        read -p "Continue? (y/N) " -n 1 -r
        echo
        if [[ ! $REPLY =~ ^[Yy]$ ]]; then
            print_info "Uninstall cancelled"
            exit "$EXIT_SUCCESS"
        fi
    fi

    # Remove binary
    if [[ -f "$target" ]]; then
        print_step "Removing binary: $target"
        if [[ -w "$(dirname "$target")" ]]; then
            rm -f "$target"
        else
            run_sudo rm -f "$target"
        fi
        print_success "Binary removed"
    else
        print_warning "Binary not found at: $target"
    fi

    # Remove empty system directories
    print_step "Removing empty system directories..."
    for dir in "$SYSTEM_LOG_DIR" "$SYSTEM_CACHE_DIR" "$SYSTEM_DATA_DIR" "$SYSTEM_CONFIG_DIR"; do
        if [[ -d "$dir" ]]; then
            if [[ -w "$(dirname "$dir")" ]]; then
                rmdir "$dir" 2>/dev/null && print_info "  Removed: $dir" || true
            else
                run_sudo rmdir "$dir" 2>/dev/null && print_info "  Removed: $dir" || true
            fi
        fi
    done

    # Remove empty user directories
    print_step "Removing empty user directories..."
    for dir in "$USER_CACHE_DIR" "$USER_DATA_DIR" "$USER_CONFIG_DIR"; do
        if [[ -d "$dir" ]]; then
            rmdir "$dir" 2>/dev/null && print_info "  Removed: $dir" || true
        fi
    done

    print_success "Uninstall complete"
    print_info "Non-empty directories were preserved"
}

# ==============================================================================
# HELP & USAGE
# ==============================================================================

# Show comprehensive help information
 show_help() {
    cat <<EOF
${COLOR_BOLD}${SCRIPT_NAME} ${SCRIPT_VERSION}${COLOR_RESET}

${COLOR_BOLD}USAGE${COLOR_RESET}
    install.sh [OPTIONS] [VERSION]

${COLOR_BOLD}OPTIONS${COLOR_RESET}
    -b, --build              Build from source instead of downloading release
    -f, --features <FLAGS>   Specify build features (default: cli)
                             See BACKEND FEATURES below for options
    -h, --help               Show this help message
    -v, --verbose            Enable verbose output
    -q, --quiet              Suppress non-essential output
    --install-dir <PATH>     Override installation directory
                             (default: /usr/local/bin)
    --log-file <PATH>        Log installation details to file
    --no-color               Disable colored output
    --uninstall              Uninstall ii from the system

${COLOR_BOLD}BACKEND FEATURES${COLOR_RESET}
    ii supports multiple backend implementations for package management:

    ${COLOR_GREEN}cli${COLOR_RESET}         CLI-based execution (default, recommended)
                    No dependencies, works everywhere

    ${COLOR_GREEN}backend${COLOR_RESET}     Enable all native library backends
                    Requires system libraries (see below)

    ${COLOR_GREEN}alpm${COLOR_RESET}        Native libalpm bindings (Arch/Manjaro)
                    Requires: libalpm-dev

    ${COLOR_GREEN}dpkg${COLOR_RESET}        Native libdpkg bindings (Debian/Ubuntu)
                    Requires: libdpkg-dev

    ${COLOR_GREEN}rpm${COLOR_RESET}         Native librpm bindings (Fedora/RHEL)
                    Requires: rpm-devel

    ${COLOR_GREEN}flatpak${COLOR_RESET}     Native libflatpak bindings (all distros)
                    Requires: libflatpak-dev

    ${COLOR_GREEN}output-capture${COLOR_RESET} Parse CLI output for display
                    Optional enhancement for CLI backend

    For complete backend documentation, see:
    https://github.com/nathansandev/ii/blob/main/dev/docs/backends.md

${COLOR_BOLD}ARGUMENTS${COLOR_RESET}
    VERSION                  Version to install (default: latest)
                             Can be a version number (e.g., 1.0.0) or 'latest'

${COLOR_BOLD}ENVIRONMENT VARIABLES${COLOR_RESET}
    INSTALL_DIR              Override installation directory
    VERSION                  Override version to install
    BUILD_FEATURES           Override build features when using --build
                             (default: cli)
    NO_COLOR                 Disable colored output (set to 'true')
    II_INSTALL_SHA256        Expected SHA-256 of this script (hex). When set,
                             the script verifies its own checksum before
                             continuing (requires running from a file, not a pipe).

${COLOR_BOLD}INTEGRITY${COLOR_RESET}
    All network fetches use HTTPS with TLS 1.2+ (curl --proto '=https').
    Pre-built release archives are verified against the release SHA256SUMS file
    before extraction. When cosign is available, SHA256SUMS is also checked
    against the keyless cosign signature attached to the release (see SECURITY.md).

    Recommended verification flow for install.sh:
      1. Download from a release (not unpinned main):
           curl -fsSL -o install.sh \\
             https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/latest/download/install.sh
      2. Optionally verify release SHA256SUMS with cosign (SECURITY.md).
      3. Run: bash install.sh
         or pin integrity: II_INSTALL_SHA256=<hash> bash install.sh

${COLOR_BOLD}EXAMPLES${COLOR_RESET}
    ${COLOR_CYAN}# Install latest release (uses default CLI backend)${COLOR_RESET}
    install.sh

    ${COLOR_CYAN}# Install specific version${COLOR_RESET}
    install.sh 1.0.0

    ${COLOR_CYAN}# Build from source with CLI backend${COLOR_RESET}
    install.sh --build

    ${COLOR_CYAN}# Build with native ALPM backend (Arch Linux)${COLOR_RESET}
    install.sh --build --features alpm

    ${COLOR_CYAN}# Build with all backends${COLOR_RESET}
    install.sh --build --features "backend,cli"

    ${COLOR_CYAN}# Install to custom directory${COLOR_RESET}
    install.sh --install-dir ~/.local/bin

    ${COLOR_CYAN}# Verbose installation with logging${COLOR_RESET}
    install.sh --verbose --log-file install.log

    ${COLOR_CYAN}# Uninstall ii${COLOR_RESET}
    install.sh --uninstall

${COLOR_BOLD}SUPPORTED ARCHITECTURES${COLOR_RESET}
    Pre-built binaries: x86_64 (AMD64), aarch64 (ARM64), armv7
    Build from source:  Any architecture supported by Rust

${COLOR_BOLD}DIRECTORIES${COLOR_RESET}
    System (require sudo):
      Config: $SYSTEM_CONFIG_DIR
      Data:   $SYSTEM_DATA_DIR
      Cache:  $SYSTEM_CACHE_DIR
      Logs:   $SYSTEM_LOG_DIR

    User (no sudo required):
      Config: $USER_CONFIG_DIR
      Data:   $USER_DATA_DIR
      Cache:  $USER_CACHE_DIR

${COLOR_BOLD}INTERRUPTION${COLOR_RESET}
    Press Ctrl+C at any time to cancel. Temporary files will be cleaned up.

${COLOR_BOLD}MORE INFORMATION${COLOR_RESET}
    Repository: https://github.com/${REPO_OWNER}/${REPO_NAME}
    Issues:    https://github.com/${REPO_OWNER}/${REPO_NAME}/issues

EOF
}

# Show version information
show_version() {
    echo "$SCRIPT_NAME $SCRIPT_VERSION"
}

# ==============================================================================
# MAIN FUNCTION
# ==============================================================================

main() {
    # Initialize
    check_bash_version
    # Verify script integrity before traps/temp dir so a bad hash cannot trigger rollback.
    verify_script_integrity
    setup_signal_handlers
    init_temp_dir
    
    # Detect system
    local distro architecture
    distro=$(detect_distro)
    architecture=$(detect_architecture)
    
    # Check sudo availability
    check_sudo_availability
    
    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case $1 in
            -h|--help)
                show_help
                exit "$EXIT_SUCCESS"
                ;;
            -V|--version)
                show_version
                exit "$EXIT_SUCCESS"
                ;;
            -v|--verbose)
                VERBOSE=true
                shift
                ;;
            -q|--quiet)
                QUIET=true
                shift
                ;;
            -b|--build)
                BUILD_FROM_SOURCE=true
                shift
                ;;
            -f|--features)
                if [[ -z "${2:-}" ]] || [[ "${2:-}" == -* ]]; then
                    die "$EXIT_INVALID_ARGS" \
                        "--features requires an argument." \
                        "Example: --features \"backend,frontend\""
                fi
                BUILD_FEATURES="$2"
                shift 2
                ;;
            --install-dir)
                if [[ -z "${2:-}" ]] || [[ "${2:-}" == -* ]]; then
                    die "$EXIT_INVALID_ARGS" \
                        "--install-dir requires a path argument." \
                        "Example: --install-dir /usr/local/bin"
                fi
                INSTALL_DIR="$2"
                shift 2
                ;;
            --log-file)
                if [[ -z "${2:-}" ]] || [[ "${2:-}" == -* ]]; then
                    die "$EXIT_INVALID_ARGS" \
                        "--log-file requires a path argument."
                fi
                LOG_FILE="$2"
                shift 2
                ;;
            --no-color)
                NO_COLOR=true
                shift
                ;;
            --uninstall)
                UNINSTALL_MODE=true
                shift
                ;;
            -*)
                die "$EXIT_INVALID_ARGS" \
                    "Unknown option: $1" \
                    "Use --help for usage information."
                ;;
            *)
                VERSION="$1"
                shift
                ;;
        esac
    done
    
    # Handle uninstall mode
    if [[ "$UNINSTALL_MODE" = true ]]; then
        uninstall_binary
        exit "$EXIT_SUCCESS"
    fi
    
    # Display header
    print_header "$SCRIPT_NAME $SCRIPT_VERSION"
    
    # Display system information
    print_info "Distribution: $distro"
    print_info "Architecture: $architecture"
    print_info "Install directory: $INSTALL_DIR"
    
    if [[ "$VERBOSE" = true ]]; then
        print_info "Verbose mode: enabled"
    fi
    
    # Build or download
    if [[ "$BUILD_FROM_SOURCE" = true ]]; then
        build_from_source
    else
        download_release "$VERSION" "$distro" "$architecture"
    fi
    
    # Create directories and install
    create_system_directories
    create_user_directories
    install_binary
    
    # Mark success
    INSTALLATION_FAILED=false
    
    # Show completion summary
    print_header "Installation Complete"
    
    print_success "ii $RESOLVED_VERSION installed successfully!"
    echo ""
    
    print_info "System directories (require sudo):"
    print_info "  Config: $SYSTEM_CONFIG_DIR"
    print_info "  Data:   $SYSTEM_DATA_DIR"
    print_info "  Cache:  $SYSTEM_CACHE_DIR"
    print_info "  Logs:   $SYSTEM_LOG_DIR"
    echo ""
    
    print_info "User directories (no sudo required):"
    print_info "  Config: $USER_CONFIG_DIR"
    print_info "  Data:   $USER_DATA_DIR"
    print_info "  Cache:  $USER_CACHE_DIR"
    echo ""
    
    print_info "Run 'ii --help' to get started"
    
    if [[ -n "$LOG_FILE" ]]; then
        print_info "Installation log saved to: $LOG_FILE"
    fi
}

# ==============================================================================
# SCRIPT ENTRY POINT
# ==============================================================================

main "$@"
