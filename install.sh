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
#   - python3 and openssl (for release signature verification)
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
readonly REPO_OWNER="davidson-nathan"
readonly REPO_NAME="ii"
readonly MIN_BASH_VERSION=4
readonly INSTALLER_RELEASE_TAG="" # RELEASE_TAG_PIN

# Compute version from git tags (same logic as generate_version.sh)
compute_script_version() {
    if [[ -n "$INSTALLER_RELEASE_TAG" ]]; then
        echo "$INSTALLER_RELEASE_TAG"
        return
    fi
    local script_dir
    if [[ -z "${BASH_SOURCE[0]:-}" ]]; then
        echo "v0.0.0-dev"
        return
    fi
    script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P) || return
    git() { command git -C "$script_dir" "$@"; }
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
        base_num=${base#v}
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
PREV_RECEIPT_BACKUP=""
ROLLBACK_READY=false
DOWNLOAD_PID=""
DOWNLOAD_LINE_ACTIVE=false
WORK_PID=""
WORK_GROUP=false
CREATED_DIRS=()
CREATED_SYSTEM_DIRS=()
CREATED_II_GROUP=false
CREATED_II_GID=""
PATH_REFRESH_NEEDED=false
PATH_CONFIG_DIR=""
UNINSTALL_MODE=false
USER_CANCELLED=false

# Logging settings
VERBOSE=false
QUIET=false
LOG_FILE=""
NO_COLOR="${NO_COLOR:-false}"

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

# Resolve color options before initializing the readonly palette.
for arg in "$@"; do
    if [[ "$arg" == "--no-color" ]]; then
        NO_COLOR=true
    fi
done

# Check if colors should be disabled
if [[ -t 1 ]] && [[ "${NO_COLOR:-}" != "true" ]] && [[ ! "${TERM:-}" =~ ^(dumb|unknown)$ ]]; then
    readonly COLOR_RESET='\033[0m'
    readonly COLOR_BOLD='\033[1m'
    readonly COLOR_GREEN='\033[0;32m'
    readonly COLOR_YELLOW='\033[0;33m'
    readonly COLOR_BLUE='\033[0;34m'
    readonly COLOR_MAGENTA='\033[0;35m'
    readonly COLOR_CYAN='\033[0;36m'
    readonly COLOR_BOLD_RED='\033[1;31m'
else
    readonly COLOR_RESET=''
    readonly COLOR_BOLD=''
    readonly COLOR_GREEN=''
    readonly COLOR_YELLOW=''
    readonly COLOR_BLUE=''
    readonly COLOR_MAGENTA=''
    readonly COLOR_CYAN=''
    readonly COLOR_BOLD_RED=''
fi

readonly COLOR_BOLD_CYAN="${COLOR_BOLD}${COLOR_CYAN}"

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
            prefix="✓"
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
        printf "    %b%s%b %s\n" "$color" "$prefix" "$COLOR_RESET" "$message"
    else
        printf "    %s\n" "$message"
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
    print_message error "$*" >&2
    exit "$exit_code"
}

# Print a centered installer banner.
print_centered() {
    local title="$1" padding
    padding=$(( (60 - ${#title}) / 2 ))
    printf '%*s%s\n' "$padding" '' "$title"
}

print_banner() {
    printf '\n%b%s%b\n' "$COLOR_BOLD_CYAN" '============================================================' "$COLOR_RESET"
    printf '%b' "$COLOR_BOLD_CYAN"
    print_centered "ii INSTALLER"
    printf '%b' "$COLOR_RESET"
    print_centered "$SCRIPT_VERSION"
    printf '%b%s%b\n' "$COLOR_BOLD_CYAN" '============================================================' "$COLOR_RESET"
}

# Keep the existing section heading for standalone actions such as uninstall.
print_header() {
    local title="$1"
    printf '\n  %b%s%b\n' "$COLOR_BOLD_CYAN" "$title" "$COLOR_RESET"
    printf '  %s\n' '------------------------------------------------'
}

print_stage() {
    if [[ "$QUIET" == true ]]; then
        return
    fi
    printf '\n  %b[%s/4] %s%b\n' "$COLOR_BOLD_CYAN" "$1" "$2" "$COLOR_RESET"
}

print_environment() {
    if [[ "$QUIET" == true ]]; then
        return
    fi
    printf '    %-12s %s\n' 'Distribution' "$1" 'Architecture' "$2" 'Install path' "$INSTALL_DIR"
}

print_completion() {
    local release="$1"
    print_stage 4 "Complete"
    print_success "ii $release installed successfully"
    if [[ "$QUIET" == true ]]; then
        return
    fi
    if [[ "$2" == true ]]; then
        printf '\n    %bSystem directories%b\n' "$COLOR_BOLD" "$COLOR_RESET"
        printf '      %-8s %s\n' 'Config' "$SYSTEM_CONFIG_DIR" 'Data' "$SYSTEM_DATA_DIR" 'Cache' "$SYSTEM_CACHE_DIR" 'Logs' "$SYSTEM_LOG_DIR"
    fi
    printf '\n    %bUser directories%b\n' "$COLOR_BOLD" "$COLOR_RESET"
    printf '      %-8s %s\n' 'Config' "$USER_CONFIG_DIR" 'Data' "$USER_DATA_DIR" 'Cache' "$USER_CACHE_DIR"
    printf '\n============================================================\n'
    print_centered "Run: ii --help"
    printf '============================================================\n'
    if [[ "$PATH_REFRESH_NEEDED" == true ]]; then
        print_info "Open a new terminal to load $PATH_CONFIG_DIR into PATH."
    fi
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
    print_message debug "$*" >&2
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

# Track only directories that this invocation actually creates.
create_tracked_directory() {
    local dir="$1" privileged="$2" parent
    [[ ! -d "$dir" ]] || return 0
    parent=$(dirname -- "$dir")
    if [[ "$parent" != "$dir" && ! -d "$parent" ]]; then
        create_tracked_directory "$parent" "$privileged"
    fi
    if [[ "$privileged" == true ]]; then
        run_sudo mkdir -m 755 -- "$dir"
        CREATED_SYSTEM_DIRS+=("$dir")
    else
        mkdir -- "$dir"
        CREATED_DIRS+=("$dir")
    fi
}

# Never recursively remove installation directories. Preserve anything that
# gained contents, including data created by another process.
cleanup_created_directories() {
    local i dir
    for ((i=${#CREATED_DIRS[@]}-1; i>=0; i--)); do
        dir=${CREATED_DIRS[i]}
        if [[ -d "$dir" ]] && ! rmdir -- "$dir" 2>/dev/null; then
            print_warning "Retained non-empty or inaccessible directory: $dir"
        fi
    done
    for ((i=${#CREATED_SYSTEM_DIRS[@]}-1; i>=0; i--)); do
        dir=${CREATED_SYSTEM_DIRS[i]}
        if (( EUID == 0 )); then
            rmdir -- "$dir" 2>/dev/null || :
        else
            sudo -n rmdir -- "$dir" 2>/dev/null || :
        fi
        if [[ -d "$dir" ]]; then
            print_warning "Retained non-empty or inaccessible directory: $dir"
        fi
    done
    if [[ "$CREATED_II_GROUP" == true && -n "$CREATED_II_GID" ]]; then
        for dir in "${CREATED_SYSTEM_DIRS[@]}"; do
            [[ ! -e "$dir" && ! -L "$dir" ]] || return 0
        done
        # The first two group fields are positional; cleanup only needs the GID and members.
        local entry gid members
        entry=$(getent group ii 2>/dev/null) || return 0
        IFS=: read -r _ _ gid members <<< "$entry"
        if [[ "$gid" == "$CREATED_II_GID" && -z "$members" ]] &&
            ! getent passwd | awk -F: -v gid="$gid" '$4 == gid {found=1} END {exit !found}'; then
            if (( EUID == 0 )); then
                groupdel ii 2>/dev/null || :
            else
                sudo -n groupdel ii 2>/dev/null || :
            fi
        fi
    fi
}

# ==============================================================================
# CLEANUP & SIGNAL HANDLING
# ==============================================================================

# Signal traps supply their exit status; cancellation uses EXIT_USER_CANCELLED.
handle_interrupt() {
    USER_CANCELLED=true
    exit "${1:-$EXIT_USER_CANCELLED}"
}

# Roll back before removing temporary backups, including on interruption.
cleanup_on_exit() {
    local exit_code=$?
    trap - EXIT
    trap '' INT TERM
    set +e
    if [[ -n "${WORK_PID:-}" ]]; then
        if [[ "$WORK_GROUP" == true ]]; then
            kill -TERM -- "-$WORK_PID" 2>/dev/null
        else
            kill -TERM "$WORK_PID" 2>/dev/null
        fi
        wait "$WORK_PID" 2>/dev/null
        WORK_PID=""
    fi
    if [[ -n "$DOWNLOAD_PID" ]]; then
        kill -TERM "$DOWNLOAD_PID" 2>/dev/null
        wait "$DOWNLOAD_PID" 2>/dev/null
        DOWNLOAD_PID=""
    fi
    if [[ "$DOWNLOAD_LINE_ACTIVE" == true ]]; then
        printf '\r\033[2K' >&2
        DOWNLOAD_LINE_ACTIVE=false
    fi
    if [[ "$exit_code" -ne 0 && "$ROLLBACK_READY" == true ]]; then
        if ! rollback_install; then
            printf 'Rollback failed. Recovery files retained at %s\n' "$TMP_BASE" >&2
            exit "$exit_code"
        fi
    fi
    if (( exit_code != 0 )); then
        cleanup_created_directories
    fi
    if [[ "$TMP_BASE" =~ ^/tmp/ii-install\.[[:alnum:]]+$ && -d "$TMP_BASE" && ! -L "$TMP_BASE" ]]; then
        rm -rf -- "$TMP_BASE" || printf 'Could not remove temporary directory: %s\n' "$TMP_BASE" >&2
    fi
    if [[ "$USER_CANCELLED" == true ]]; then
        print_warning "Installation cancelled."
    fi
    exit "$exit_code"
}

# Set up signal handlers
setup_signal_handlers() {
    trap 'handle_interrupt 130' INT
    trap 'handle_interrupt 143' TERM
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
        # shellcheck source=/dev/null
        source /etc/os-release
        case "$ID" in
            arch|manjaro|endeavouros|garuda)
                echo "arch"
                ;;
            ubuntu)
                echo "ubuntu"
                ;;
            debian|linuxmint|pop|elementary|kali)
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
    if [[ $EUID -eq 0 ]] || command_exists sudo; then
        HAS_SUDO=true
    else
        HAS_SUDO=false
    fi
    
    print_debug "Sudo available: $HAS_SUDO"
}

# Run command with sudo if available
# Usage: run_sudo <command> [args...]
run_sudo() {
    if [[ $EUID -eq 0 ]]; then
        "$@"
    elif [[ "$HAS_SUDO" = true ]]; then
        sudo "$@"
    else
        "$@"
    fi
}

# Require sudo for critical operations
require_sudo() {
    if [[ "$USER_CANCELLED" = true ]]; then
        handle_interrupt "$EXIT_USER_CANCELLED"
    fi
    
    if [[ "$HAS_SUDO" = false ]]; then
        die "$EXIT_PERMISSION_DENIED" \
            "This operation requires sudo. Please install sudo or run as root."
    fi
}

# ==============================================================================
# NETWORK FUNCTIONS
# ==============================================================================

# Secure curl options shared by foreground and interruptible downloads.
CURL_OPTIONS=(--proto '=https' --tlsv1.2 -fsSL)

# Secure curl wrapper with TLS 1.2+
# Usage: curl_secure <url> [curl_options...]
curl_secure() {
    curl "${CURL_OPTIONS[@]}" "$@"
}

# Render a compact progress line below the current installer step.
render_download_progress() {
    local bytes="$1" total="$2" percent filled_count filled empty
    if [[ "$total" =~ ^[0-9]+$ ]] && (( total > 0 )); then
        percent=$((bytes * 100 / total))
        (( percent <= 100 )) || percent=100
        filled_count=$((percent * 24 / 100))
        printf -v filled '%*s' "$filled_count" ''
        printf -v empty '%*s' "$((24 - filled_count))" ''
        filled=${filled// /━}
        empty=${empty// /─}
        printf '\r\033[2K    %b[%b%s%b%s%b] %3d%%%b' \
            "$COLOR_BLUE" "$COLOR_CYAN" "$filled" "$COLOR_BLUE" "$empty" \
            "$COLOR_BLUE" "$percent" "$COLOR_RESET" >&2
    else
        printf '\r\033[2K    %b→%b %d KiB downloaded' \
            "$COLOR_BLUE" "$COLOR_RESET" "$((bytes / 1024))" >&2
    fi
}

# Keep curl quiet and render progress ourselves. The tracked PID lets the
# EXIT trap stop the actual download before removing its temporary files.
curl_download() {
    local destination="$2"
    local headers="$TMP_BASE/download.headers" errors="$TMP_BASE/download.errors"
    local bytes=0 total="" status=0 interactive=false
    if [[ "${DOWNLOAD_METADATA:-false}" != true && "$QUIET" != true && -t 1 && -t 2 && "${TERM:-}" != dumb ]]; then
        interactive=true
    fi
    curl "${CURL_OPTIONS[@]}" --dump-header "$headers" "$@" 2>"$errors" &
    DOWNLOAD_PID=$!
    if [[ "$interactive" == true ]]; then
        DOWNLOAD_LINE_ACTIVE=true
        while kill -0 "$DOWNLOAD_PID" 2>/dev/null; do
            if [[ -f "$destination" ]]; then
                bytes=$(wc -c < "$destination")
            fi
            # Redirect headers can include their own Content-Length. Read
            # the final response only after the destination receives data.
            if [[ -f "$headers" && -z "$total" ]] && (( bytes > 0 )); then
                total=$(awk '
                    tolower($0) ~ /^http\// { length_value = "" }
                    tolower($0) ~ /^content-length:/ {
                        gsub(/\r/, "", $2); length_value = $2
                    }
                    END { if (length_value ~ /^[0-9]+$/) print length_value }
                ' "$headers")
            fi
            render_download_progress "$bytes" "$total"
            sleep 0.15
        done
    fi
    wait "$DOWNLOAD_PID" || status=$?
    DOWNLOAD_PID=""
    if [[ "$DOWNLOAD_LINE_ACTIVE" == true ]]; then
        printf '\r\033[2K' >&2
    fi
    DOWNLOAD_LINE_ACTIVE=false
    if (( status != 0 )) && [[ "$VERBOSE" == true ]]; then
        cat "$errors" >&2
    fi
    return "$status"
}

# Resolve the latest release through GitHub's release redirect.
resolve_version_tag() {
    local requested="$1"
    if [[ "$requested" == latest ]]; then
        local url
        url=$(curl_secure -o /dev/null -w '%{url_effective}' \
            "https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/latest") || return 1
        requested=${url##*/}
    fi
    [[ "$requested" =~ ^v?[a-zA-Z0-9][a-zA-Z0-9._+-]*$ ]] || return 1
    if [[ "$requested" == v* ]]; then
        printf '%s\n' "$requested"
    else
        printf 'v%s\n' "$requested"
    fi
}

# ==============================================================================
# DOWNLOAD & VERIFICATION FUNCTIONS
# ==============================================================================

# Download and verify release binary
# Usage: download_release <version> <distro> <architecture>
# Populated in published installers by scripts/pin-installer.py.
pinned_archive_hash() {
    case "$1" in
        # RELEASE_ARCHIVE_PINS
        *) return 1 ;;
    esac
}

download_release() {
    local requested_version="$1"
    local distro="$2"
    local architecture="$3"
    
    
    # Resolve version
    local version_tag
    version_tag=$(resolve_version_tag "$requested_version") || die "$EXIT_NETWORK_ERROR" \
        "Could not resolve the requested release."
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
        ubuntu)    suffix="ubuntu" ;;
        fedora)    suffix="fedora" ;;
        opensuse)  suffix="opensuse" ;;
        *)         suffix="linux" ;;
    esac
    
    local base_url="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/download/${version_tag}"
    
    # Download checksums
    print_step "Downloading checksums..."
    if ! DOWNLOAD_METADATA=true curl_download -o "$TMP_CHECKSUMS" "${base_url}/SHA256SUMS"; then
        die "$EXIT_NETWORK_ERROR" \
            "Failed to download checksums." \
            "Try building from source: install.sh --build"
    fi

    # Authenticate the manifest with the public key embedded in this installer.
    local signature_path="$TMP_BASE/SHA256SUMS.ed25519"
    DOWNLOAD_METADATA=true curl_download -o "$signature_path" "${base_url}/SHA256SUMS.ed25519" \
        || die "$EXIT_INSTALLATION_FAILED" "Missing release signature."
    if ! command_exists openssl || ! command_exists python3; then
        die "$EXIT_DEPENDENCY_MISSING" \
            "openssl and python3 are required to verify release signatures."
    fi
    python3 - "$TMP_BASE" <<'PYKEY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
p.joinpath("public.der").write_bytes(bytes.fromhex(
    "302a300506032b6570032100"
    "6b1d5555159217577d4d3a2a0ce2b74055d25c495e529dbe448805c797d6bd1d"))
PYKEY
    printf 'ii-release-v1\0%s\0' "$version_tag" > "$TMP_BASE/message"
    cat "$TMP_CHECKSUMS" >> "$TMP_BASE/message"
    openssl pkeyutl -verify -pubin -keyform DER -inkey "$TMP_BASE/public.der" \
        -rawin -in "$TMP_BASE/message" -sigfile "$signature_path" >/dev/null 2>&1 \
        || die "$EXIT_INSTALLATION_FAILED" "Release manifest signature verification failed."

    # Try distro-specific binary, fallback to static
    local archive_name="ii-${version_tag}-${architecture}-${suffix}.tar.gz"
    local archive_path="$TMP_BASE/$archive_name"
    
    print_step "Downloading binary for $distro..."
    if ! curl_download -o "$archive_path" "${base_url}/${archive_name}"; then
        print_info "Distro-specific binary not found, trying Linux build..."
        archive_name="ii-${version_tag}-${architecture}-linux.tar.gz"
        archive_path="$TMP_BASE/$archive_name"
        curl_download -o "$archive_path" "${base_url}/${archive_name}" \
            || die "$EXIT_NETWORK_ERROR" "Failed to download the release archive."
    fi
    
    local pinned_hash actual_checksum
    pinned_hash=$(python3 - "$TMP_CHECKSUMS" "$archive_name" <<'PYSUM'
from pathlib import Path
import re, sys
matches = []
for line in Path(sys.argv[1]).read_text().splitlines():
    fields = line.split()
    if len(fields) != 2 or not re.fullmatch(r"[0-9a-fA-F]{64}", fields[0]):
        raise SystemExit(1)
    if fields[1].removeprefix("*").removeprefix("./") == sys.argv[2]:
        matches.append(fields[0].lower())
if len(matches) != 1:
    raise SystemExit(1)
print(matches[0])
PYSUM
    ) || die "$EXIT_INSTALLATION_FAILED" "Missing or invalid signed archive checksum."
    actual_checksum=$(sha256sum "$archive_path" | awk '{print $1}')
    [[ "$actual_checksum" == "$pinned_hash" ]] || die "$EXIT_INSTALLATION_FAILED" "Archive pin mismatch."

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
    
    "$TMP_BIN" __verify-release "$version_tag" "$TMP_CHECKSUMS" "$signature_path" "$archive_name" "$actual_checksum" \
        || die "$EXIT_INSTALLATION_FAILED" "Release signature verification failed."
    print_success "Binary downloaded and verified"
}

# ==============================================================================
# BUILD FUNCTIONS
# ==============================================================================

# Build from source using cargo
build_from_source() {

    # Check for cargo
    if ! command_exists cargo; then
        die "$EXIT_DEPENDENCY_MISSING" \
            "cargo not found. Install Rust toolchain: https://rustup.rs/"
    fi

    local source_dir
    if [[ -z "${BASH_SOURCE[0]:-}" ]]; then
        die "$EXIT_INVALID_ARGS" "Run --build from an installer file in the ii source checkout."
    fi
    source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
    if [[ ! -f "$source_dir/Cargo.toml" || ! -f "$source_dir/src/main.rs" ]]; then
        die "$EXIT_INVALID_ARGS" "The installer must be in the ii source checkout for --build."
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

    if command_exists setsid; then
        setsid cargo build --manifest-path "$source_dir/Cargo.toml" --target-dir "$source_dir/target" --release --features "$BUILD_FEATURES" &
        WORK_GROUP=true
    else
        cargo build --manifest-path "$source_dir/Cargo.toml" --target-dir "$source_dir/target" --release --features "$BUILD_FEATURES" &
        WORK_GROUP=false
    fi
    WORK_PID=$!
    local build_status=0
    wait "$WORK_PID" || build_status=$?
    WORK_PID=""
    if (( build_status != 0 )); then
        die "$EXIT_INSTALLATION_FAILED" "Build failed. Check error messages above."
    fi

    # Copy binary to temp location
    cp "$source_dir/target/release/ii" "$TMP_BIN"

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
    
    if [[ "$HAS_SUDO" = false ]]; then
        print_warning "sudo not available. Skipping system directories."
        print_info "Create manually or run as root for system-wide installation."
        return 0
    fi
    
    print_step "Creating directories..."
    
    # Set up ii group for shared access
    local group_owner="root:root"
    if ! getent group ii &>/dev/null; then
        if run_sudo groupadd -r ii 2>/dev/null; then
            group_owner="root:ii"
            CREATED_II_GROUP=true
            CREATED_II_GID=$(getent group ii | cut -d: -f3)
        else
            print_warning "Could not create 'ii' group. Using root ownership."
        fi
    else
        group_owner="root:ii"
    fi
    
    local dir
    for dir in "$SYSTEM_CONFIG_DIR" "$SYSTEM_DATA_DIR" "$SYSTEM_CACHE_DIR" "$SYSTEM_LOG_DIR"; do
        if [[ -L "$dir" ]]; then
            die "$EXIT_PERMISSION_DENIED" "Refusing symlinked system directory: $dir"
        elif [[ -d "$dir" ]]; then
            continue
        fi
        create_tracked_directory "$dir" true
        run_sudo chown "$group_owner" "$dir"
    done
    
    print_success "System directories created"
}

# Create user directories (no sudo required)
create_user_directories() {
    
    print_step "Creating directories..."
    
    for dir in "$USER_CONFIG_DIR" "$USER_DATA_DIR" "$USER_CACHE_DIR"; do
        create_tracked_directory "$dir" false
    done
    
    print_success "User directories created"
}

# Add user-owned installations to the user's shell startup files. A child
# installer cannot change the environment of the shell that launched it.
configure_user_path() {
    [[ $EUID -ne 0 ]] || return 0
    local install_path
    install_path=$(cd -- "$INSTALL_DIR" && pwd -P) || return 0
    case "$install_path" in
        "$HOME"/*) ;;
        *) return 0 ;;
    esac
    # Leave startup files and the completion output alone when already on PATH.
    case ":${PATH:-}:" in
        *:"$install_path":*) return 0 ;;
    esac

    local shell_name="${SHELL:-}"
    shell_name="${shell_name##*/}"
    case "$shell_name" in
        bash|zsh|fish) ;;
        *)
            print_warning "Add $install_path to PATH in your shell configuration."
            return 0
            ;;
    esac
    if ! python3 - "$install_path" "$shell_name" <<'PY'
import os
import shlex
import sys
from pathlib import Path

directory, shell = sys.argv[1:]
home = Path.home()
if shell == "bash":
    login = next((home / name for name in (".bash_profile", ".bash_login", ".profile")
                  if (home / name).exists()), home / ".profile")
    files = [home / ".bashrc", login]
elif shell == "zsh":
    files = [Path(os.environ.get("ZDOTDIR") or home) / ".zshrc"]
else:
    files = [Path(os.environ.get("XDG_CONFIG_HOME") or home / ".config") / "fish/conf.d/ii-path.fish"]

if shell == "fish":
    quoted = "'" + directory.replace("\\", "\\\\").replace("'", "\\'") + "'"
    line = "fish_add_path -- " + quoted
else:
    quoted = shlex.quote(directory)
    line = 'case ":$PATH:" in *:' + quoted + ':*) ;; *) export PATH=' + quoted + ':"$PATH" ;; esac'
marker = "# ii installer PATH"
for file in files:
    file.parent.mkdir(parents=True, exist_ok=True)
    content = file.read_text() if file.exists() else ""
    block = marker + "\n" + line + "\n"
    if block not in content:
        with file.open("a") as stream:
            stream.write(("\n" if content and not content.endswith("\n") else "") + block)
PY
    then
        print_warning "Could not update shell startup files. Add $install_path to PATH manually."
        return 0
    fi
    PATH_REFRESH_NEEDED=true
    PATH_CONFIG_DIR="$install_path"
}

# ==============================================================================
# INSTALLATION FUNCTIONS
# ==============================================================================

# Validate ownership without executing the installed binary. Privileged
# operations additionally require a root-controlled path and receipt.
verify_managed_install() {
    local target="$INSTALL_DIR/ii" privileged=false
    if ! command_exists python3; then
        die "$EXIT_DEPENDENCY_MISSING" "python3 is required to verify an existing installation."
    fi
    if [[ $EUID -eq 0 || ! -w "$INSTALL_DIR" ]]; then
        privileged=true
    fi
    if ! python3 - "$target" "$privileged" <<'PYVERIFY'
import hashlib
import json
import os
import stat
import sys

try:
    target, privileged = sys.argv[1:]
    path = os.path.abspath(target)
    if os.path.realpath(target) != path:
        raise ValueError("symlinked installation paths are not supported")
    receipt = os.path.join(os.path.dirname(path), ".ii-install.json")
    for entry in (path, receipt):
        info = os.lstat(entry)
        if not stat.S_ISREG(info.st_mode):
            raise ValueError("binary and receipt must be regular files")
        if privileged == "true" and (info.st_uid != 0 or info.st_mode & 0o022):
            raise ValueError("privileged installation files must be root-controlled")
    if not os.access(path, os.X_OK):
        raise ValueError("installed binary is not executable")
    if privileged == "true":
        parent = os.path.dirname(path)
        while True:
            info = os.lstat(parent)
            if not stat.S_ISDIR(info.st_mode) or info.st_uid != 0 or info.st_mode & 0o022:
                raise ValueError("privileged installation directories must be root-controlled")
            if parent == "/":
                break
            parent = os.path.dirname(parent)
    with open(receipt, encoding="utf-8") as file:
        record = json.load(file)
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(chunk)
    if record.get("schema") != 1 or record.get("executable") != path or record.get("sha256") != digest.hexdigest():
        raise ValueError("installation receipt does not match the binary")
except (OSError, ValueError, TypeError, AttributeError) as error:
    print(f"Installation verification failed: {error}", file=sys.stderr)
    sys.exit(1)
PYVERIFY
    then
        die "$EXIT_INSTALLATION_FAILED" "Refusing to modify an unverified installation."
    fi
    local query
    for query in dpkg-query rpm pacman; do
        if command_exists "$query"; then
            local owned=false
            case "$query" in
                dpkg-query) if "$query" -S "$target" &>/dev/null; then owned=true; fi ;;
                rpm) if "$query" -qf "$target" &>/dev/null; then owned=true; fi ;;
                pacman) if "$query" -Qo "$target" &>/dev/null; then owned=true; fi ;;
            esac
            if [[ "$owned" == true ]]; then
                die "$EXIT_INSTALLATION_FAILED" "Use the distribution package manager for $target."
            fi
        fi
    done
    return 0
}

# Install the binary
install_binary() {
    
    local target="${INSTALL_DIR}/ii"
    
    # Create install directory if needed
    if [[ ! -d "$INSTALL_DIR" ]]; then
        print_step "Creating install directory: $INSTALL_DIR"
        local parent
        parent=$(dirname -- "$INSTALL_DIR")
        while [[ ! -d "$parent" && "$parent" != / && "$parent" != . ]]; do
            parent=$(dirname -- "$parent")
        done
        if [[ -w "$parent" ]]; then
            create_tracked_directory "$INSTALL_DIR" false
        else
            create_tracked_directory "$INSTALL_DIR" true
        fi
    fi
    
    # Never overwrite an unmanaged or modified installation.
    if [[ -e "$target" || -L "$target" ]]; then
        if [[ -L "$target" || ! -f "$INSTALL_DIR/.ii-install.json" ]]; then
            die "$EXIT_INSTALLATION_FAILED" "Existing ii has no standalone receipt. Use its owner or move it after verification."
        fi
        verify_managed_install
    elif [[ -e "$INSTALL_DIR/.ii-install.json" || -L "$INSTALL_DIR/.ii-install.json" ]]; then
        die "$EXIT_INSTALLATION_FAILED" "An orphaned installation receipt exists. Recover it before installing."
    fi

    # Backup existing binary
    if [[ -f "$target" ]]; then
        PREV_BIN_BACKUP="$TMP_BASE/ii.prev.backup"
        cp "$target" "$PREV_BIN_BACKUP"
        PREV_RECEIPT_BACKUP="$TMP_BASE/ii.prev.receipt"
        cp "$INSTALL_DIR/.ii-install.json" "$PREV_RECEIPT_BACKUP"
        print_info "Backed up existing binary"
    fi
    
    # Rollback is safe only after the previous binary has been backed up.
    ROLLBACK_READY=true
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
            install -m 755 "$PREV_BIN_BACKUP" "$target" || return 1
            install -m 644 "$PREV_RECEIPT_BACKUP" "$INSTALL_DIR/.ii-install.json" || return 1
        else
            run_sudo install -m 755 "$PREV_BIN_BACKUP" "$target" || return 1
            run_sudo install -m 644 "$PREV_RECEIPT_BACKUP" "$INSTALL_DIR/.ii-install.json" || return 1
        fi
        print_info "Previous binary restored"
    elif [[ -f "$target" ]]; then
        print_info "Removing partially installed binary..."
        if [[ -w "$INSTALL_DIR" ]]; then
            rm -f -- "$target" "$INSTALL_DIR/.ii-install.json" || return 1
        else
            run_sudo rm -f -- "$target" "$INSTALL_DIR/.ii-install.json" || return 1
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

    local target="${INSTALL_DIR}/ii"
    if [[ ! -x "$target" ]]; then
        die "$EXIT_INSTALLATION_FAILED" "Installed binary unavailable. Verify ownership and recover manually."
    fi
    verify_managed_install
    if [[ -w "$INSTALL_DIR" ]]; then
        "$target" self-uninstall
    else
        run_sudo "$target" self-uninstall
    fi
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
                             User-local installs update shell startup PATH.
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
    https://github.com/davidson-nathan/ii/blob/main/dev/docs/backends.md

${COLOR_BOLD}ARGUMENTS${COLOR_RESET}
    VERSION                  For legacy release installers only.
                             Source checkouts require --build.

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
    Release archives require a signed SHA256SUMS manifest and trusted pins.
    The source checkout has no release pins. Build from the checkout with
    install.sh --build, or download a verified package from the release page.

${COLOR_BOLD}EXAMPLES${COLOR_RESET}
    ${COLOR_CYAN}# Build from source with CLI backend${COLOR_RESET}
    install.sh --build

    ${COLOR_CYAN}# Build with native ALPM backend (Arch Linux)${COLOR_RESET}
    install.sh --build --features alpm

    ${COLOR_CYAN}# Build with all backends${COLOR_RESET}
    install.sh --build --features "backend,cli"

    ${COLOR_CYAN}# Install to custom directory${COLOR_RESET}
    install.sh --build --install-dir ~/.local/bin

    ${COLOR_CYAN}# Verbose installation with logging${COLOR_RESET}
    install.sh --build --verbose --log-file install.log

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
    print_banner
    print_stage 1 "System detection"
    print_environment "$distro" "$architecture"
    
    if [[ "$VERBOSE" = true ]]; then
        print_info "Verbose mode: enabled"
    fi
    
    # Build or download
    if [[ "$BUILD_FROM_SOURCE" = true ]]; then
        print_stage 2 "Build from source"
        build_from_source
    else
        print_stage 2 "Download and verify release"
        download_release "$VERSION" "$distro" "$architecture"
    fi
    
    # Create directories and install
    print_stage 3 "Install ii"
    if [[ "$INSTALL_DIR" == /usr/local/bin || "$INSTALL_DIR" == /usr/bin ]]; then
        create_system_directories
    fi
    create_user_directories
    install_binary
    local installed_version
    installed_version=$("$TMP_BIN" --version | awk '{print $2}')
    if [[ -w "$INSTALL_DIR" ]]; then
        "$INSTALL_DIR/ii" self-register --release "$installed_version"
    else
        run_sudo "$INSTALL_DIR/ii" self-register --release "$installed_version"
    fi
    
    # Mark success
    ROLLBACK_READY=false
    configure_user_path
    
    # Show completion summary
    local system_dirs=false
    if [[ ( "$INSTALL_DIR" == /usr/local/bin || "$INSTALL_DIR" == /usr/bin ) && "$HAS_SUDO" == true ]]; then
        system_dirs=true
    fi
    print_completion "$RESOLVED_VERSION" "$system_dirs"
    
    if [[ -n "$LOG_FILE" ]]; then
        print_info "Installation log saved to: $LOG_FILE"
    fi
}

# ==============================================================================
# SCRIPT ENTRY POINT
# ==============================================================================

main "$@"
